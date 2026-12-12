/**
 * SessionDO — Durable Object managing a single paired device session.
 *
 * Responsibilities:
 *   - WebSocket relay: bridges macOS <-> iOS connections (one socket per role),
 *     using the Hibernatable WebSockets API so an idle session does not pin the
 *     DO in memory or accrue duration billing, and survives DO eviction.
 *   - Push registration: stores APNs tokens per paired iOS device.
 *   - Push notifications: sends APNs alerts when iOS is offline.
 *   - Pending state: stores the approvals/prompts snapshot for offline iOS.
 *   - Read-only viewers (Chau7 Next only, docs/remote-control/VIEWER-PROTOCOL.md):
 *     routes the cleartext viewer frames (0x60 to 0x64) between the Mac and
 *     its viewers, and, for a DO named `share:<code>`, records which device
 *     shares that code.
 *
 * The Worker performs token authentication before any request reaches this DO;
 * the DO additionally enforces single-use nonces (replay defense), per-route
 * rate limits, and strict payload validation.
 */
import {
  readJsonBody,
  validatePendingState,
  validatePushNotify,
  validatePushRegister
} from './validation.js';
import {
  apnsCollapseID,
  buildApnsPayload,
  parseApnsReason,
  shouldRemoveRegistration
} from './apns.js';
import { RateLimiter } from './ratelimit.js';
import { parseToken, TOKEN_TTL_SECONDS } from './token.js';
import { ReceiveWindow, relayAckTotal, relayBackpressureAction } from './backpressure.js';
import {
  isCredentialAdmissionAllowed,
  isPhoneAdmitted,
  nextPhonePolicy,
  resolveAuthMode
} from './auth.js';
import { ViewerRouter, shareRegistryName } from './viewer.js';

interface PushRegistration {
  pairedDeviceId: string;
  deviceName?: string;
  pushToken: string;
  pushTopic: string;
  pushEnvironment: 'development' | 'production';
  notificationsAuthorized: boolean;
  updatedAt: string;
  revision?: string;
}

interface PushNotifyPayload {
  kind: string;
  title: string;
  body: string;
  request_id?: string;
  prompt_id?: string;
  open_approvals?: boolean;
}

interface PendingStatePayload {
  approvals: unknown[];
  interactive_prompts: unknown[];
  updated_at?: string;
}

interface Env {
  SESSION?: DurableObjectNamespace;
  RELAY_AUTH_KEYS?: string;
  RELAY_REVOKED_DEVICES?: string;
  ENVIRONMENT?: string;
  RELAY_ALLOW_UNAUTHENTICATED?: string;
  APNS_TOKEN_BROKER: DurableObjectNamespace;
  APNS_TEAM_ID?: string;
  APNS_KEY_ID?: string;
  APNS_PRIVATE_KEY?: string;
}

const REGISTRATIONS_KEY = 'push_registrations';
const PENDING_STATE_KEY = 'pending_state';
const SEEN_NONCES_KEY = 'seen_nonces';
/** Phones the Mac trusts, and whether the shared iOS credential is refused. */
const PHONE_POLICY_KEY = 'phone_policy';

interface PhonePolicy {
  phones: string[];
  locked: boolean;
}
/** Share code the Mac registered for read-only viewers (Chau7 Next). */
const VIEWER_SHARE_KEY = 'viewer_share_code';
/** In a `share:<code>` registry DO: the device id sharing the code. */
const SHARE_DEVICE_KEY = 'share_device';
export const PENDING_RETENTION_MS = 4 * 60 * 60 * 1000;
export const REGISTRATION_RETENTION_MS = 30 * 24 * 60 * 60 * 1000;

/** Reject relayed frames larger than this (matches the platform WS message limit). */
const MAX_FRAME_BYTES = 1024 * 1024;
/** A viewer only sends small join/leave frames. */
const MAX_VIEWER_MESSAGE_BYTES = 4 * 1024;
/** Device id that registered the share code (for unregistering after close). */
const SHARE_OWNER_KEY = 'viewer_share_owner';
/** Upper bound on retained nonces; bounded anyway by TTL + rate limits. */
const MAX_SEEN_NONCES = 2000;

type Role = 'mac' | 'ios';

interface ViewerEntry {
  code: string;
  viewerId: string | null;
  closed: boolean;
}

interface SocketAttachment {
  deviceId?: string;
  keyId?: string;
  role?: string;
  /** Present when the phone connected with a per-phone (v4) credential. */
  phoneId?: string;
  viewer?: ViewerEntry;
}

export class SessionDO {
  private readonly state: DurableObjectState;
  private readonly env: Env;
  private readonly rateLimiter = new RateLimiter();
  /** Unacknowledged bytes per phone socket; rebuilt after hibernation. */
  private readonly receiveWindows = new WeakMap<WebSocket, ReceiveWindow>();
  constructor(state: DurableObjectState, env: Env) {
    this.state = state;
    this.env = env;
    // Adopt legacy stored records on activation. This initialization performs
    // only transactional storage I/O, never network or provider-token signing.
    this.state.blockConcurrencyWhile(() =>
      this.state.storage.transaction((storage) => this.expireStoredState(storage, Date.now()))
    );
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const parts = url.pathname.split('/').filter(Boolean);

    const route = parts[0];
    if (!route) return new Response('Not Found', { status: 404 });
    if (!this.rateLimiter.allow(route, Date.now())) {
      return new Response('Too Many Requests', { status: 429, headers: { 'Retry-After': '1' } });
    }

    if (route === 'connect') {
      return this.handleConnect(request, url);
    }
    // Internal routes, reached only through the Worker's /view/<code>.
    if (route === 'viewer' && parts.length === 2 && parts[1]) {
      return this.handleViewerConnect(request, parts[1]);
    }
    if (route === 'share' && parts.length === 2 && parts[1]) {
      return this.handleShareRegistry(request, parts[1]);
    }
    if (route === 'viewattempt') {
      // The rate limit above is the whole check (one DO per client IP).
      return new Response(null, { status: 204 });
    }
    if (route === 'push' && parts.length === 3) {
      if (request.method !== 'POST') {
        return new Response('Method Not Allowed', { status: 405, headers: { Allow: 'POST' } });
      }
      const operation = parts[1];
      if (operation === 'register') {
        return this.handlePushRegister(request);
      }
      if (operation === 'notify') {
        return this.handlePushNotify(request);
      }
    }
    if (route === 'phones' && parts.length === 2) {
      return this.handlePhonePolicy(request);
    }
    if (route === 'pending' && parts.length === 2) {
      if (request.method === 'GET') {
        const refused = await this.refusePhone(request);
        if (refused) return refused;
        return this.handlePendingState(request);
      }
      if (request.method === 'POST') {
        return this.handlePendingSync(request);
      }
      if (request.method === 'DELETE') {
        return this.handlePendingDelete(request);
      }
      return new Response('Method Not Allowed', {
        status: 405,
        headers: { Allow: 'GET, POST, DELETE' }
      });
    }
    return new Response('Not Found', { status: 404 });
  }

  // --- WebSocket relay (Hibernatable WebSockets API) ------------------------

  private async handleConnect(request: Request, url: URL): Promise<Response> {
    if (request.headers.get('Upgrade')?.toLowerCase() !== 'websocket') {
      return new Response('Expected WebSocket', { status: 426 });
    }
    const role = url.searchParams.get('role');
    if (role !== 'mac' && role !== 'ios') {
      return new Response('Missing role', { status: 400 });
    }
    if (role === 'ios') {
      const refused = await this.refusePhone(request);
      if (refused) return refused;
    }
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) {
      return nonceFailure;
    }

    // Replace any existing socket for this role.
    for (const existing of this.state.getWebSockets(role)) {
      try {
        existing.close(1000, 'Replaced by new connection');
      } catch {
        // Ignore close errors.
      }
    }

    const pair = new WebSocketPair();
    const client = pair[0];
    const server = pair[1];
    // Tag with the role so the message handler can locate the peer after the DO
    // hibernates and is re-instantiated with no in-memory socket references.
    const deviceId = url.pathname.split('/').filter(Boolean)[1];
    const bearer = request.headers.get('Authorization')?.replace(/^Bearer /, '');
    const parsedBearer = bearer ? parseToken(bearer) : null;
    const keyId = bearer ? parsedBearer?.keyId : 'development';
    server.serializeAttachment({ deviceId, role, keyId, phoneId: parsedBearer?.phoneId });
    this.state.acceptWebSocket(server, [role]);

    return new Response(null, { status: 101, webSocket: client });
  }

  private socketIsAuthorized(ws: WebSocket): boolean {
    try {
      const metadata = ws.deserializeAttachment() as {
        deviceId?: string;
        keyId?: string;
        role?: string;
      } | null;
      if (
        metadata &&
        isCredentialAdmissionAllowed(
          resolveAuthMode(this.env),
          metadata.deviceId,
          metadata.keyId,
          metadata.role
        )
      )
        return true;
    } catch {
      /* Missing or malformed legacy attachments fail closed. */
    }
    try {
      ws.close(1008, 'Relay credential expired or revoked');
    } catch {
      /* Already closed. */
    }
    return false;
  }

  async webSocketMessage(ws: WebSocket, message: ArrayBuffer | string): Promise<void> {
    if (this.state.getTags(ws).includes('viewer')) {
      if (typeof message !== 'string' && message.byteLength <= MAX_VIEWER_MESSAGE_BYTES) {
        (await this.viewerRouter()).onViewerMessage(ws, message);
      }
      return;
    }
    if (!this.socketIsAuthorized(ws)) return;
    const tags = this.state.getTags(ws);
    const role: Role | undefined = tags.includes('mac')
      ? 'mac'
      : tags.includes('ios')
        ? 'ios'
        : undefined;
    if (!role) {
      return;
    }

    const size = typeof message === 'string' ? message.length : message.byteLength;
    if (size > MAX_FRAME_BYTES) {
      try {
        ws.close(1009, 'Frame too large');
      } catch {
        // Ignore close errors.
      }
      return;
    }

    if (role === 'mac') {
      // Viewer frames (0x60 to 0x64) are for the relay and the viewers,
      // never for the phone.
      const router = await this.viewerRouter();
      const viewerFrame = router.onMacFrame(message);
      if (viewerFrame.handled) {
        if (viewerFrame.share !== undefined) {
          await this.applyShare(router, viewerFrame.share);
        }
        return;
      }
    }

    if (role === 'ios') {
      // The phone's report of how much it has taken in is for the relay only.
      const ackTotal = relayAckTotal(message);
      if (ackTotal !== null) {
        this.receiveWindow(ws).recordAck(ackTotal);
        return;
      }
    }

    const peerRole: Role = role === 'mac' ? 'ios' : 'mac';
    for (const peer of this.state.getWebSockets(peerRole)) {
      if (!this.socketIsAuthorized(peer)) continue;
      // Only a phone is measured, and only once it has acknowledged.
      const window = peerRole === 'ios' ? this.receiveWindow(peer) : null;
      const backpressureAction = relayBackpressureAction(window?.outstanding ?? 0, message);
      if (backpressureAction === 'close') {
        // Receiver is hopelessly behind; shed it rather than grow memory.
        try {
          peer.close(1013, 'Receiver overloaded');
        } catch {
          // Ignore close errors.
        }
        continue;
      }
      if (backpressureAction === 'drop-grid') {
        // A full grid is replaceable state. Preserve ordered output/control
        // frames and let the next coalesced grid catch the viewport up.
        continue;
      }
      try {
        peer.send(message);
        window?.recordSend(size);
      } catch {
        // Ignore send errors; the close/error handler will clean up.
      }
    }
  }

  private receiveWindow(ws: WebSocket): ReceiveWindow {
    let window = this.receiveWindows.get(ws);
    if (!window) {
      window = new ReceiveWindow();
      this.receiveWindows.set(ws, window);
    }
    return window;
  }

  // --- Per-phone admission ---------------------------------------------------

  /**
   * The Worker has verified the token's signature. This decides whether that
   * credential may still use this Mac's namespace: a per-phone credential must
   * be on the Mac's list, and the credential all phones share is refused once
   * the Mac has removed a phone.
   */
  private async refusePhone(request: Request): Promise<Response | null> {
    const header = request.headers.get('Authorization') ?? '';
    const parsed = header.startsWith('Bearer ')
      ? parseToken(header.slice('Bearer '.length).trim())
      : null;
    if (!parsed) return null; // Only reachable in explicitly configured open mode.
    const policy = await this.state.storage.get<PhonePolicy>(PHONE_POLICY_KEY);
    if (isPhoneAdmitted(policy, parsed.phoneId)) return null;
    return new Response('Phone not admitted', { status: 403 });
  }

  /** PUT /phones/<deviceId>: the Mac's full list of phones it trusts. */
  private async handlePhonePolicy(request: Request): Promise<Response> {
    if (request.method !== 'PUT') {
      return new Response('Method Not Allowed', { status: 405, headers: { Allow: 'PUT' } });
    }
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) return nonceFailure;
    const body = await readJsonBody(request);
    if (!body.ok) return new Response(body.message, { status: body.status });
    const phones = (body.value as { phones?: unknown } | null)?.phones;
    const { policy, removed } = await this.state.storage.transaction(async (storage) => {
      const stored = await storage.get<PhonePolicy>(PHONE_POLICY_KEY);
      const next = nextPhonePolicy(stored, phones);
      if (next) await storage.put(PHONE_POLICY_KEY, next);
      return {
        policy: next,
        removed: Boolean(next && stored?.phones.some((id) => !next.phones.includes(id)))
      };
    });
    if (!policy) return new Response('Invalid phone list', { status: 400 });
    // A phone that is connected right now and no longer admitted is cut off.
    // When a phone was just removed, a socket opened with a pairing-window
    // credential may be that phone's, so only listed phones stay connected.
    for (const ws of this.state.getWebSockets('ios')) {
      const phoneId = (ws.deserializeAttachment() as SocketAttachment | null)?.phoneId;
      const listed = phoneId !== undefined && policy.phones.includes(phoneId);
      if (removed ? !listed : !isPhoneAdmitted(policy, phoneId)) {
        try {
          ws.close(1008, 'Phone no longer admitted');
        } catch {
          // Already closed.
        }
      }
    }
    return Response.json({ locked: policy.locked, phones: policy.phones.length });
  }

  async webSocketClose(
    ws: WebSocket,
    code: number,
    _reason: string,
    _wasClean: boolean
  ): Promise<void> {
    const tags = this.state.getTags(ws);
    if (tags.includes('viewer')) {
      (await this.viewerRouter()).onViewerClose(ws);
    } else if (tags.includes('mac')) {
      // Another Mac socket means this one was replaced: its viewers end, the
      // share stays (the agent registers it again on the new connection).
      const replaced = this.state.getWebSockets('mac').some((other) => other !== ws);
      const router = await this.viewerRouter();
      const code = router.macDisconnected({ keepShare: replaced });
      if (code) {
        await this.state.storage.delete(VIEWER_SHARE_KEY);
        await this.updateShareRegistry('unregister', code);
      }
    }
    // Hibernatable sockets are removed from getWebSockets() automatically once
    // closed; explicitly closing the server side completes the handshake.
    try {
      ws.close(code <= 1000 || code >= 4000 ? code : 1000, 'closing');
    } catch {
      // Already closed.
    }
  }

  async webSocketError(ws: WebSocket): Promise<void> {
    if (this.state.getTags(ws).includes('viewer')) {
      (await this.viewerRouter()).onViewerClose(ws);
    }
    try {
      ws.close(1011, 'WebSocket error');
    } catch {
      // Ignore close errors.
    }
  }

  // --- Read-only viewers (docs/remote-control/VIEWER-PROTOCOL.md) ----------

  /**
   * The viewer router over this DO's hibernatable viewer sockets. Its state
   * lives in the socket attachments and in storage (the share code), so it
   * is rebuilt on every use and survives eviction.
   */
  private async viewerRouter(): Promise<ViewerRouter> {
    const shareCode = (await this.state.storage.get<string>(VIEWER_SHARE_KEY)) ?? null;
    const store = {
      list: () => this.state.getWebSockets('viewer'),
      get: (socket: WebSocket): ViewerEntry | null => {
        try {
          const attachment = socket.deserializeAttachment() as SocketAttachment | null;
          return attachment?.viewer ?? null;
        } catch {
          return null;
        }
      },
      set: (socket: WebSocket, entry: ViewerEntry) => {
        socket.serializeAttachment({ role: 'viewer', viewer: entry } satisfies SocketAttachment);
      }
    };
    const sendToMac = (bytes: Uint8Array): boolean => {
      for (const mac of this.state.getWebSockets('mac')) {
        if (!this.socketIsAuthorized(mac)) continue;
        try {
          mac.send(bytes);
          return true;
        } catch {
          // Try the next socket, if any.
        }
      }
      return false;
    };
    return new ViewerRouter({ sendToMac, store, shareCode });
  }

  /** A viewer's WebSocket for share code `code` (routed here by the Worker). */
  private async handleViewerConnect(request: Request, code: string): Promise<Response> {
    if (request.headers.get('Upgrade')?.toLowerCase() !== 'websocket') {
      return new Response('Expected WebSocket', { status: 426 });
    }
    const router = await this.viewerRouter();
    const pair = new WebSocketPair();
    const client = pair[0];
    const server = pair[1];
    this.state.acceptWebSocket(server, ['viewer']);
    if (!router.acceptViewer(server, code)) {
      // Rejected and closed by the router; keep it out of the viewer list.
      server.serializeAttachment({
        role: 'viewer',
        viewer: { code: '', viewerId: null, closed: true }
      } satisfies SocketAttachment);
    }
    return new Response(null, { status: 101, webSocket: client });
  }

  /** Applies VIEWER_SHARE from the Mac: storage, then the share registry. */
  private async applyShare(router: ViewerRouter, code: string | null): Promise<void> {
    const { unregister, register } = router.setShare(code);
    if (router.shareCode) {
      await this.state.storage.put(VIEWER_SHARE_KEY, router.shareCode);
    } else {
      await this.state.storage.delete(VIEWER_SHARE_KEY);
    }
    if (unregister) {
      await this.updateShareRegistry('unregister', unregister);
    }
    if (register) {
      await this.updateShareRegistry('register', register);
    }
  }

  /** The Mac's device id (from its socket attachment). */
  private macDeviceId(): string | undefined {
    for (const mac of this.state.getWebSockets('mac')) {
      try {
        const attachment = mac.deserializeAttachment() as SocketAttachment | null;
        if (attachment?.deviceId) return attachment.deviceId;
      } catch {
        // Ignore malformed attachments.
      }
    }
    return undefined;
  }

  /** Tells the registry object of `code` (named `share:<code>`) about us. */
  private async updateShareRegistry(
    operation: 'register' | 'unregister',
    code: string
  ): Promise<void> {
    const namespace = this.env.SESSION;
    const deviceId = this.macDeviceId() ?? (await this.state.storage.get<string>(SHARE_OWNER_KEY));
    if (!namespace || !deviceId) {
      return;
    }
    if (operation === 'register') {
      await this.state.storage.put(SHARE_OWNER_KEY, deviceId);
    }
    try {
      const stub = namespace.get(namespace.idFromName(shareRegistryName(code)));
      await stub.fetch(
        new Request(`https://internal/share/${operation}`, {
          method: 'POST',
          body: JSON.stringify({ device_id: deviceId })
        })
      );
    } catch (error) {
      console.error('share registry error:', error);
    }
    if (operation === 'unregister' && !(await this.state.storage.get(VIEWER_SHARE_KEY))) {
      await this.state.storage.delete(SHARE_OWNER_KEY);
    }
  }

  /**
   * The registry for one share code: which device shares it. The first
   * device keeps the code until it unregisters it, so another Mac cannot
   * take over a code that is in use.
   */
  private async handleShareRegistry(request: Request, operation: string): Promise<Response> {
    if (operation === 'lookup') {
      const device = await this.state.storage.get<string>(SHARE_DEVICE_KEY);
      return device
        ? Response.json({ device_id: device })
        : new Response('Unknown share code', { status: 404 });
    }
    if (request.method !== 'POST') {
      return new Response('Method Not Allowed', { status: 405, headers: { Allow: 'POST' } });
    }
    let body: { device_id?: unknown };
    try {
      body = (await request.json()) as { device_id?: unknown };
    } catch {
      return new Response('Invalid JSON', { status: 400 });
    }
    if (typeof body.device_id !== 'string' || !body.device_id) {
      return new Response('Missing device_id', { status: 400 });
    }
    const current = await this.state.storage.get<string>(SHARE_DEVICE_KEY);
    if (operation === 'register') {
      if (current && current !== body.device_id) {
        return new Response('Share code in use', { status: 409 });
      }
      await this.state.storage.put(SHARE_DEVICE_KEY, body.device_id);
      return new Response(null, { status: 204 });
    }
    if (operation === 'unregister') {
      if (current === body.device_id) {
        await this.state.storage.delete(SHARE_DEVICE_KEY);
      }
      return new Response(null, { status: 204 });
    }
    return new Response('Not Found', { status: 404 });
  }

  // --- Replay defense -------------------------------------------------------

  /** Atomically retain every live nonce; a full budget fails closed. */
  private async consumeNonce(request: Request): Promise<Response | null> {
    const header = request.headers.get('Authorization') ?? '';
    if (!header.startsWith('Bearer ')) {
      return null;
    }
    const parsed = parseToken(header.slice('Bearer '.length).trim());
    if (!parsed) {
      return null; // Only reachable in explicitly configured open mode.
    }
    const now = Date.now();
    const expiresAt = (parsed.ts + TOKEN_TTL_SECONDS) * 1000;
    const result = await this.state.storage.transaction(async (transaction) => {
      await this.expireStoredState(transaction, now);
      const stored = (await transaction.get<Record<string, number>>(SEEN_NONCES_KEY)) ?? {};
      // Client-controlled names must never invoke Object.prototype setters.
      const seen: Record<string, number> = Object.create(null);
      for (const [nonce, expiry] of Object.entries(stored)) {
        if (Number.isFinite(expiry) && expiry + 1000 > now) {
          seen[nonce] = expiry;
        }
      }
      if (Object.hasOwn(seen, parsed.nonce)) {
        return 'replay';
      }
      if (Object.keys(seen).length >= MAX_SEEN_NONCES) {
        return 'full';
      }
      seen[parsed.nonce] = expiresAt;
      await transaction.put(SEEN_NONCES_KEY, seen);
      await this.scheduleAlarmEarlier(transaction, expiresAt + 1000);
      return 'accepted';
    });
    if (result === 'replay') {
      return new Response('Token already used', { status: 409 });
    }
    if (result === 'full') {
      return new Response('Replay budget exhausted', {
        status: 429,
        headers: { 'Retry-After': String(TOKEN_TTL_SECONDS) }
      });
    }
    return null;
  }

  // --- Push registration ----------------------------------------------------

  private async handlePushRegister(request: Request): Promise<Response> {
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) {
      return nonceFailure;
    }
    const parsed = await readJsonBody(request);
    if (!parsed.ok) {
      return new Response(parsed.message, { status: parsed.status });
    }
    const validation = validatePushRegister(parsed.value);
    if (!validation.ok) {
      return new Response(validation.message, { status: 400 });
    }
    const payload = validation.value;

    // A registration is either complete or a revocation. Keep the revision
    // stable if the storage transaction has to retry.
    const { paired_device_id: id, push_token, push_topic, push_environment } = payload;
    const registration: PushRegistration | undefined =
      payload.notifications_authorized && push_token && push_topic && push_environment
        ? {
            pairedDeviceId: id,
            deviceName: payload.device_name,
            pushToken: push_token,
            pushTopic: push_topic,
            pushEnvironment: push_environment,
            notificationsAuthorized: true,
            updatedAt: new Date().toISOString(),
            revision: crypto.randomUUID()
          }
        : undefined;
    await this.changeRegistrations((next) => {
      if (registration) next[id] = registration;
      else delete next[id];
    });
    return new Response(null, { status: 204 });
  }

  private async handlePushNotify(request: Request): Promise<Response> {
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) {
      return nonceFailure;
    }
    const parsed = await readJsonBody(request);
    if (!parsed.ok) {
      return new Response(parsed.message, { status: parsed.status });
    }
    const validation = validatePushNotify(parsed.value);
    if (!validation.ok) {
      return new Response(validation.message, { status: 400 });
    }
    const payload = validation.value;

    const registrations = Object.values(await this.loadRegistrations()).filter(
      (registration) =>
        registration.notificationsAuthorized && registration.pushToken && registration.pushTopic
    );
    if (registrations.length === 0) {
      return new Response(null, { status: 204 });
    }

    // Send concurrently, but collect dead registrations and remove them in a
    // single read-modify-write afterwards to avoid lost-update races.
    const outcomes = await Promise.all(
      registrations.map(async (registration) => {
        try {
          const { status, reason } = await this.sendAPNSNotification(registration, payload);
          return { registration, status, reason };
        } catch {
          // A transport failure for one recipient must not discard successful
          // deliveries or permanent feedback for other recipients.
          console.warn('APNs push failed before delivery was confirmed');
          return { registration, status: 503, reason: 'transport_error' };
        }
      })
    );
    const dead = outcomes
      .filter(({ status, reason }) => shouldRemoveRegistration(status, reason))
      .map(({ registration }) => registration);
    if (dead.length > 0) {
      await this.changeRegistrations((next) => {
        for (const failed of dead) {
          const current = next[failed.pairedDeviceId];
          // Provider feedback belongs to the version actually sent. A refresh
          // (even with identical token/time) or revocation during network I/O
          // must survive late feedback. Legacy records have no revision.
          if (
            current &&
            current.revision === failed.revision &&
            current.updatedAt === failed.updatedAt &&
            current.pushToken === failed.pushToken &&
            current.pushTopic === failed.pushTopic &&
            current.pushEnvironment === failed.pushEnvironment
          ) {
            delete next[failed.pairedDeviceId];
          }
        }
      });
    }

    // If not a single registration was delivered to, surface the failure so
    // the agent logs it and (crucially) does not mark the notification as
    // pushed — it stays eligible for the next flush.
    const anyDelivered = outcomes.some(({ status }) => status >= 200 && status < 300);
    if (!anyDelivered) {
      const reasons = [...new Set(outcomes.map(({ reason, status }) => reason ?? String(status)))];
      return new Response(`push delivery failed: ${reasons.join(',')}`, { status: 502 });
    }

    return new Response(null, { status: 204 });
  }

  /** All expiry reads, deletes and alarm changes share the storage transaction owner. */
  private async expireStoredState(
    storage: DurableObjectTransaction,
    now: number,
    change?: (registrations: Record<string, PushRegistration>) => void
  ): Promise<void> {
    const [pending, stored, nonces] = await Promise.all([
      storage.get<PendingStatePayload>(PENDING_STATE_KEY),
      storage.get<Record<string, PushRegistration>>(REGISTRATIONS_KEY),
      storage.get<Record<string, number>>(SEEN_NONCES_KEY)
    ]);
    const registrations: Record<string, PushRegistration> | undefined = change
      ? Object.assign(Object.create(null), stored)
      : stored;
    if (change && registrations) change(registrations);
    let earliest = Infinity;
    if (pending) {
      const expiry = Date.parse(pending.updated_at ?? '') + PENDING_RETENTION_MS;
      if (!Number.isFinite(expiry) || expiry <= now) {
        await storage.delete(PENDING_STATE_KEY);
      } else {
        earliest = Math.min(earliest, expiry);
      }
    }
    if (registrations) {
      const retained: Record<string, PushRegistration> = Object.create(null);
      for (const [id, registration] of Object.entries(registrations)) {
        const expiry = Date.parse(registration.updatedAt) + REGISTRATION_RETENTION_MS;
        if (Number.isFinite(expiry) && expiry > now) {
          retained[id] = registration;
          earliest = Math.min(earliest, expiry);
        }
      }
      if (Object.keys(retained).length === 0) {
        await storage.delete(REGISTRATIONS_KEY);
      } else if (change || Object.keys(retained).length !== Object.keys(registrations).length) {
        await storage.put(REGISTRATIONS_KEY, retained);
      }
    }
    if (nonces) {
      const retained: Record<string, number> = Object.create(null);
      for (const [nonce, expiry] of Object.entries(nonces)) {
        // Token validation floors time to seconds and includes ts + TTL.
        // Retain through the END of that second, including legacy entries.
        if (Number.isFinite(expiry) && expiry + 1000 > now) {
          retained[nonce] = expiry;
          earliest = Math.min(earliest, expiry + 1000);
        }
      }
      if (Object.keys(retained).length === 0) {
        await storage.delete(SEEN_NONCES_KEY);
      } else if (Object.keys(retained).length !== Object.keys(nonces).length) {
        await storage.put(SEEN_NONCES_KEY, retained);
      }
    }
    if (Number.isFinite(earliest)) {
      await storage.setAlarm(earliest);
    } else {
      await storage.deleteAlarm();
    }
  }

  private async scheduleAlarmEarlier(
    storage: DurableObjectTransaction,
    expiry: number
  ): Promise<void> {
    const alarm = await storage.getAlarm();
    if (alarm === null || expiry < alarm) {
      await storage.setAlarm(expiry);
    }
  }

  async alarm(): Promise<void> {
    await this.state.storage.transaction((storage) => this.expireStoredState(storage, Date.now()));
  }

  private async loadRegistrations(): Promise<Record<string, PushRegistration>> {
    return this.state.storage.transaction(async (storage) => {
      await this.expireStoredState(storage, Date.now());
      const stored = await storage.get<Record<string, PushRegistration>>(REGISTRATIONS_KEY);
      return Object.assign(Object.create(null), stored ?? {});
    });
  }

  private async changeRegistrations(
    change: (registrations: Record<string, PushRegistration>) => void
  ): Promise<void> {
    await this.state.storage.transaction((storage) =>
      this.expireStoredState(storage, Date.now(), change)
    );
  }

  // --- Pending state --------------------------------------------------------

  private async loadPendingState(): Promise<PendingStatePayload> {
    return this.state.storage.transaction(async (storage) => {
      await this.expireStoredState(storage, Date.now());
      return (
        (await storage.get<PendingStatePayload>(PENDING_STATE_KEY)) ?? {
          approvals: [],
          interactive_prompts: [],
          updated_at: new Date(0).toISOString()
        }
      );
    });
  }

  private async handlePendingDelete(request: Request): Promise<Response> {
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) {
      return nonceFailure;
    }
    await this.state.storage.transaction(async (storage) => {
      await storage.delete(PENDING_STATE_KEY);
      await this.expireStoredState(storage, Date.now());
    });
    return new Response(null, { status: 204 });
  }

  private async handlePendingState(request: Request): Promise<Response> {
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) {
      return nonceFailure;
    }
    const state = await this.loadPendingState();
    return Response.json(state);
  }

  private async handlePendingSync(request: Request): Promise<Response> {
    const nonceFailure = await this.consumeNonce(request);
    if (nonceFailure) {
      return nonceFailure;
    }
    const parsed = await readJsonBody(request);
    if (!parsed.ok) {
      return new Response(parsed.message, { status: parsed.status });
    }
    const validation = validatePendingState(parsed.value);
    if (!validation.ok) {
      return new Response(validation.message, { status: 400 });
    }
    const nextState: PendingStatePayload = {
      ...validation.value,
      updated_at: new Date().toISOString()
    };
    await this.state.storage.transaction(async (storage) => {
      await storage.put(PENDING_STATE_KEY, nextState);
      await this.scheduleAlarmEarlier(storage, Date.now() + PENDING_RETENTION_MS);
    });
    return Response.json(nextState);
  }

  // --- APNs -----------------------------------------------------------------

  private async sendAPNSNotification(
    registration: PushRegistration,
    payload: PushNotifyPayload
  ): Promise<{ status: number; reason?: string }> {
    const { APNS_TEAM_ID, APNS_KEY_ID, APNS_PRIVATE_KEY } = this.env;
    if (!APNS_TEAM_ID || !APNS_KEY_ID || !APNS_PRIVATE_KEY) {
      // Fail LOUD: this used to fake a 204 success, which silently dropped
      // every push on deployments missing the secrets and let the agent
      // mark the notification as delivered forever.
      console.error(
        'APNs push dropped: APNS_TEAM_ID / APNS_KEY_ID / APNS_PRIVATE_KEY worker secrets are not configured'
      );
      return { status: 503, reason: 'apns_not_configured' };
    }

    const host =
      registration.pushEnvironment === 'production'
        ? 'https://api.push.apple.com'
        : 'https://api.sandbox.push.apple.com';
    let authToken: string;
    try {
      authToken = await this.getAPNSToken(APNS_TEAM_ID, APNS_KEY_ID);
    } catch (error) {
      console.warn(`APNs push deferred: provider token unavailable: ${String(error)}`);
      return { status: 503, reason: 'apns_provider_token_unavailable' };
    }
    const body = buildApnsPayload(payload);

    const headers: Record<string, string> = {
      authorization: `bearer ${authToken}`,
      'apns-push-type': 'alert',
      'apns-priority': '10',
      'apns-topic': registration.pushTopic,
      // Store-and-forward: without an expiration, APNs delivers-once and a
      // phone that is off-network at send time never sees the alert. Four
      // hours matches how long a pending approval is plausibly actionable.
      'apns-expiration': String(Math.floor(Date.now() / 1000) + 4 * 60 * 60),
      'content-type': 'application/json'
    };
    const collapseID = apnsCollapseID(payload);
    if (collapseID) {
      headers['apns-collapse-id'] = collapseID;
    }

    const response = await fetch(`${host}/3/device/${registration.pushToken}`, {
      method: 'POST',
      headers,
      body: JSON.stringify(body)
    });

    let reason: string | undefined;
    if (response.status >= 400) {
      let text = '';
      try {
        text = await response.text();
      } catch {
        // APNs body unavailable; status alone is still logged below.
      }
      reason = parseApnsReason(text);
      if (reason === 'TooManyProviderTokenUpdates') {
        await this.reportProviderTokenRateLimit(APNS_TEAM_ID, APNS_KEY_ID);
      }
      console.warn(
        `APNs push failed: status=${response.status} permanent=${shouldRemoveRegistration(response.status, reason)}`
      );
    }
    return { status: response.status, reason };
  }

  private async getAPNSToken(teamID: string, keyID: string): Promise<string> {
    const brokerID = this.env.APNS_TOKEN_BROKER.idFromName(`${teamID}:${keyID}`);
    const response = await this.env.APNS_TOKEN_BROKER.get(brokerID).fetch(
      new Request('https://apns-token-broker/token', { method: 'POST' })
    );
    if (!response.ok) {
      throw new Error(`broker_status_${response.status}`);
    }
    const payload: unknown = await response.json();
    if (
      !payload ||
      typeof payload !== 'object' ||
      !('token' in payload) ||
      typeof payload.token !== 'string' ||
      !payload.token.trim()
    ) {
      throw new Error('broker_missing_token');
    }
    return payload.token;
  }

  private async reportProviderTokenRateLimit(teamID: string, keyID: string): Promise<void> {
    const brokerID = this.env.APNS_TOKEN_BROKER.idFromName(`${teamID}:${keyID}`);
    try {
      await this.env.APNS_TOKEN_BROKER.get(brokerID).fetch(
        new Request('https://apns-token-broker/provider-update-rate-limited', { method: 'POST' })
      );
    } catch (error) {
      console.warn(`APNs provider-token backoff report failed: ${String(error)}`);
    }
  }
}
