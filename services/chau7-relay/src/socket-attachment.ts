import { normalizeShareCode } from './viewer.js';

interface ViewerEntry {
  code: string;
  viewerId: string | null;
  closed: boolean;
}

type SocketAttachment =
  | { role: 'mac' | 'ios'; deviceId: string; keyId: string; phoneId?: string }
  | { role: 'viewer'; viewer: ViewerEntry };

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

// Attachments can survive multiple Worker versions. Never infer a credential
// or a viewer from a partial record after hibernation.
export function readAttachment(socket: {
  deserializeAttachment(): unknown;
}): SocketAttachment | null {
  let value: unknown;
  try {
    value = socket.deserializeAttachment();
  } catch {
    // Unreadable legacy attachments have no access.
    return null;
  }
  if (!record(value)) return null;
  const { role, deviceId, keyId, phoneId, viewer } = value;
  if (role === 'viewer' && record(viewer)) {
    const { code, viewerId, closed } = viewer;
    if (
      typeof code === 'string' &&
      (normalizeShareCode(code) === code || (closed === true && code === '')) &&
      (viewerId === null || typeof viewerId === 'string') &&
      typeof closed === 'boolean'
    )
      return { role, viewer: { code, viewerId, closed } };
  }
  if (
    (role === 'mac' || role === 'ios') &&
    typeof deviceId === 'string' &&
    deviceId &&
    typeof keyId === 'string' &&
    keyId &&
    (phoneId === undefined || typeof phoneId === 'string')
  )
    return { role, deviceId, keyId, phoneId };
  return null;
}

export type { SocketAttachment, ViewerEntry };
