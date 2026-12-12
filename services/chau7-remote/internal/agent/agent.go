package agent

import (
	"bufio"
	"bytes"
	"context"
	"crypto/cipher"
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/coder/websocket"
	"golang.org/x/crypto/chacha20poly1305"
	"golang.org/x/crypto/curve25519"
	"golang.org/x/crypto/hkdf"

	"github.com/chau7/chau7-remote/internal/protocol"
)

const (
	defaultRelayURL = "wss://relay.chau7.sh/connect"
	pairingTTL      = 10 * time.Minute
	maxFrameSize    = 5 * 1024 * 1024
	// The relay closes a socket that sends it a larger message.
	maxRelayFrameSize = 1024 * 1024
	// Relay HTTP work waiting behind a slow relay; beyond this it is dropped.
	relayWorkBacklog    = 256
	relayRequestTimeout = 10 * time.Second
	// An idle Mac may wait hours for a phone. WebSocket control frames
	// keep that hop open without waking the phone or consuming a session sequence.
	relayPingInterval = 10 * time.Minute
	relayPongTimeout  = 30 * time.Second
	// How long a claimed iOS identity stays provisional, waiting for the peer to
	// prove it holds the matching private key by completing the encrypted
	// handshake. Short: a real phone completes it in well under a second.
	pendingPairTTL = 60 * time.Second
)

// The Mac host routes helper stdout to debug and stderr to warnings.
var lifecycleLog = log.New(os.Stdout, "", log.LstdFlags)

// pendingPair is an iOS identity claimed by a pair request but not yet proven.
// It becomes trusted only when the peer completes the encrypted handshake.
type pendingPair struct {
	iosName   string
	iosPub    string
	claimedAt time.Time
}

type Agent struct {
	socketPath   string
	relayBaseURL string
	macName      string
	statePath    string

	state           *State
	credentialsPath string
	credentials     *RelayCredentials

	pairingCode    string
	pairingExpires time.Time
	// pairingKey is a 32-byte secret shown only in the QR. A pair request
	// proves knowledge of it without sending it, so the relay never sees a
	// value that would let it pair a key of its own.
	pairingKey []byte

	// A pair request names an iOS identity but does not yet prove the sender
	// holds the private key for it. Trust is only persisted once the peer
	// completes the encrypted handshake (see confirmPendingPair), because that
	// is the one step a relay replaying a cleartext PAIR_REQUEST cannot fake.
	pendingPairMu sync.Mutex
	// Relay HTTP calls (pending state, push) run here, in order, so a slow
	// relay never holds up terminal output or input.
	relayWorkOnce sync.Once
	relayWorkCh   chan func()
	// Whether the relay enforces the list of phones this Mac trusts; see
	// relay_phones.go.
	phoneCredentialsSupported atomic.Bool
	pendingPair               *pendingPair

	ipcMu   sync.Mutex
	ipcConn *net.UnixConn

	wsMu           sync.Mutex
	wsConn         *websocket.Conn
	relayStatus    string
	relayRetryInMS int64

	stateMu sync.Mutex // protects a.state reads/writes

	// encryptedRelaySendMu keeps outbound encrypted sequence assignment and
	// WebSocket writes in the same order. The iOS replay guard accepts only
	// strictly increasing encrypted frame sequences.
	encryptedRelaySendMu sync.Mutex
	sessionMu            sync.Mutex
	crypto               *cryptoSession
	macNonce             []byte
	iosNonce             []byte
	currentIOSPub        string
	currentPeerID        string
	currentPeerName      string
	sessionReady         bool
	// sendSeq is the agent-owned outbound sequence used for encrypted nonces.
	// A frame's IPC sequence belongs to the app and must not define the relay
	// send direction's nonce space.
	sendSeq        uint64
	maxReceivedSeq uint64

	pairingMu         sync.Mutex
	pairingAttempts   int
	pairingLockoutEnd time.Time

	clientStateMu           sync.Mutex
	currentClientAppState   string
	currentClientStreamMode string
	notifiedApprovalIDs     map[string]time.Time
	notifiedPromptIDs       map[string]time.Time
	notifiedEventKeys       map[string]time.Time

	pendingStateMu sync.Mutex
	// sessionEpoch identifies one agent crypto-session generation; it changes
	// on resetSession so clients can detect restarts. stateVersion is a
	// monotonic counter over pending-state snapshots within an epoch — a
	// client must ignore a snapshot whose (epoch, version) is not newer than
	// the last one it applied.
	sessionEpoch string
	stateVersion uint64
	// macSpineSeq is the highest spine_seq any Mac payload has carried.
	// Deliberately NOT reset in resetSession: it is Mac-app-scoped, not
	// crypto-epoch-scoped, and the durable spine keeps it monotonic across
	// Mac restarts too.
	macSpineSeq      uint64
	pendingApprovals map[string]ApprovalNotificationPayload
	pendingPrompts   map[string]RemoteInteractivePrompt

	// Read-only viewers (viewer.go), created on first use.
	viewersOnce sync.Once
	viewers     *viewerHub
}

type HelloPayload struct {
	DeviceID   string `json:"device_id"`
	Role       string `json:"role"`
	Nonce      string `json:"nonce"`
	PubKeyFP   string `json:"pub_key_fp"`
	AppVersion string `json:"app_version"`
}

type PairRequestPayload struct {
	DeviceID string `json:"device_id"`
	// PairingCode is sent only by phones older than the pairing proof. It
	// crosses the relay in cleartext and no longer authorises anything.
	PairingCode string `json:"pairing_code,omitempty"`
	// PairingProof is base64 HMAC-SHA256 over the request, keyed by the
	// pairing key from the QR. See pairingProof.
	PairingProof string `json:"pairing_proof,omitempty"`
	IOSPub       string `json:"ios_pub"`
	IOSName      string `json:"ios_name"`
}

type PairAcceptPayload struct {
	DeviceID string `json:"device_id"`
	MacPub   string `json:"mac_pub"`
	MacName  string `json:"mac_name"`
}

type PairRejectPayload struct {
	Reason string `json:"reason"`
}

type SessionReadyPayload struct {
	SessionID string `json:"session_id"`
}

type SessionStatusPayload struct {
	Status           string `json:"status"`
	PairedDeviceID   string `json:"paired_device_id,omitempty"`
	PairedDeviceName string `json:"paired_device_name,omitempty"`
}

type RelayStatusPayload struct {
	Status    string `json:"status"`
	RetryInMS int64  `json:"retry_in_ms,omitempty"`
}

type RemoteClientStatePayload struct {
	AppState                string `json:"app_state"`
	StreamMode              string `json:"stream_mode"`
	TerminalPresentation    string `json:"terminal_presentation,omitempty"`
	SupportsOutputTiming    bool   `json:"supports_output_timing,omitempty"`
	PushToken               string `json:"push_token,omitempty"`
	PushTopic               string `json:"push_topic,omitempty"`
	PushEnvironment         string `json:"push_environment,omitempty"`
	NotificationsAuthorized bool   `json:"notifications_authorized"`
}

// ApprovalNotificationPayload mirrors the Swift ApprovalRequestPayload
// (Chau7Core/Remote/RemoteWirePayloads.swift). Carry every field so the
// REST /pending re-encode is lossless relative to the WS frame.
type ApprovalNotificationPayload struct {
	RequestID        string `json:"request_id"`
	Command          string `json:"command"`
	FlaggedCommand   string `json:"flagged_command"`
	Timestamp        string `json:"timestamp,omitempty"`
	TabTitle         string `json:"tab_title,omitempty"`
	ToolName         string `json:"tool_name,omitempty"`
	ProjectName      string `json:"project_name,omitempty"`
	BranchName       string `json:"branch_name,omitempty"`
	CurrentDirectory string `json:"current_directory,omitempty"`
	RecentCommand    string `json:"recent_command,omitempty"`
	ContextNote      string `json:"context_note,omitempty"`
	SessionID        string `json:"session_id,omitempty"`
	// Pre-formatted push text composed on the Mac by the shared
	// NotificationContentFormatter. When present the agent relays it
	// verbatim instead of formatting locally.
	PushTitle    string `json:"push_title,omitempty"`
	PushSubtitle string `json:"push_subtitle,omitempty"`
	PushBody     string `json:"push_body,omitempty"`
	// SpineSeq is the Mac's event-spine high-water at emit time. When
	// present, syncPendingState stamps state_version from it (monotonic
	// across Mac app restarts). Pointer so absence (old Macs) is
	// distinguishable from zero.
	SpineSeq             *uint64 `json:"spine_seq,omitempty"`
	Severity             string  `json:"severity,omitempty"`
	ResponseConfirmation bool    `json:"response_confirmation,omitempty"`
}

type ApprovalResponsePayload struct {
	RequestID     string `json:"request_id"`
	Approved      bool   `json:"approved"`
	ExpectsResult bool   `json:"expects_result,omitempty"`
}

type InteractivePromptNotification struct {
	ID       string `json:"id"`
	Prompt   string `json:"prompt"`
	TabTitle string `json:"tab_title,omitempty"`
	ToolName string `json:"tool_name,omitempty"`
}

type RemoteInteractivePromptOption struct {
	ID            string `json:"id"`
	Label         string `json:"label"`
	Response      string `json:"response"`
	IsDestructive bool   `json:"is_destructive,omitempty"`
}

type RemoteInteractivePrompt struct {
	ID               string                          `json:"id"`
	TabID            uint32                          `json:"tab_id"`
	PaneID           string                          `json:"pane_id,omitempty"`
	TabTitle         string                          `json:"tab_title"`
	ToolName         string                          `json:"tool_name"`
	ProjectName      string                          `json:"project_name,omitempty"`
	BranchName       string                          `json:"branch_name,omitempty"`
	CurrentDirectory string                          `json:"current_directory,omitempty"`
	Prompt           string                          `json:"prompt"`
	Detail           string                          `json:"detail,omitempty"`
	Options          []RemoteInteractivePromptOption `json:"options"`
	// MultiSelect marks AskUserQuestion multi-select prompts (additive;
	// absent/false for single-select and for older Macs).
	MultiSelect bool `json:"multi_select,omitempty"`
	// DetectedAt is Swift's Date wire encoding: seconds since 2001-01-01
	// (timeIntervalSinceReferenceDate), a JSON number — not a string.
	DetectedAt float64 `json:"detected_at"`
	// Pre-formatted push text from the Mac (relayed verbatim when present).
	PushTitle    string `json:"push_title,omitempty"`
	PushSubtitle string `json:"push_subtitle,omitempty"`
}

type InteractivePromptListPayload struct {
	Prompts []RemoteInteractivePrompt `json:"prompts"`
	// SpineSeq mirrors ApprovalNotificationPayload.SpineSeq (list-level).
	SpineSeq *uint64 `json:"spine_seq,omitempty"`
}

type PushRegistrationPayload struct {
	PairedDeviceID          string `json:"paired_device_id"`
	DeviceName              string `json:"device_name,omitempty"`
	PushToken               string `json:"push_token,omitempty"`
	PushTopic               string `json:"push_topic,omitempty"`
	PushEnvironment         string `json:"push_environment,omitempty"`
	NotificationsAuthorized bool   `json:"notifications_authorized"`
}

type PushNotifyPayload struct {
	Kind          string `json:"kind"`
	Title         string `json:"title"`
	Subtitle      string `json:"subtitle,omitempty"`
	Body          string `json:"body"`
	RequestID     string `json:"request_id,omitempty"`
	PromptID      string `json:"prompt_id,omitempty"`
	ThreadID      string `json:"thread_id,omitempty"`
	IdentityKey   string `json:"identity_key,omitempty"`
	OpenApprovals bool   `json:"open_approvals"`
}

type PendingStatePayload struct {
	Approvals          []ApprovalNotificationPayload `json:"approvals"`
	InteractivePrompts []RemoteInteractivePrompt     `json:"interactive_prompts"`
	// SessionEpoch + StateVersion order snapshots: within one epoch, higher
	// version wins; a new epoch resets the client's arbitration state.
	SessionEpoch string `json:"session_epoch,omitempty"`
	StateVersion uint64 `json:"state_version,omitempty"`
}

type TabSwitchPayload struct {
	TabID uint32 `json:"tab_id"`
}

// NotificationEventPayload mirrors Swift's RemoteNotificationEventPayload
// (frame 0x52): a user-facing notification composed on the Mac, relayed as a
// push when the client is push-eligible. The agent dedups on IdentityKey and
// never formats.
type NotificationEventPayload struct {
	Kind        string `json:"kind"`
	IdentityKey string `json:"identity_key"`
	Title       string `json:"title"`
	Subtitle    string `json:"subtitle,omitempty"`
	Body        string `json:"body"`
	ThreadID    string `json:"thread_id,omitempty"`
}

type PairingInfoPayload struct {
	RelayURL    string `json:"relay_url"`
	DeviceID    string `json:"device_id"`
	MacPub      string `json:"mac_pub"`
	PairingCode string `json:"pairing_code"`
	// PairingKey is the base64 pairing key. It belongs in the QR only.
	PairingKey string `json:"pairing_key"`
	ExpiresAt  string `json:"expires_at"`
	// RelaySecret carries only the derived iOS role credential for this Mac.
	// Neither the server root nor the Mac role credential is paired.
	RelaySecret string `json:"relay_secret"`
	RelayKeyID  string `json:"relay_key_id"`
	// RelayPairID and RelayPairSecret are a relay credential good only until
	// the pairing code expires. A phone uses it to reach the Mac for pairing
	// and is then given a credential of its own. Absent on a relay that does
	// not support per-phone credentials.
	RelayPairID     string `json:"relay_pair_id,omitempty"`
	RelayPairSecret string `json:"relay_pair_secret,omitempty"`
}

type cryptoSession struct {
	aead cipher.AEAD
	// sendNoncePrefix is used for frames this endpoint (the Mac) sends; recv is
	// the peer's (iOS) send prefix. Direction-separated prefixes keep the two
	// directions from reusing a (key, nonce) pair even though both sequence
	// counters start at 1. See the iOS RemoteCryptoSession for the mirror.
	sendNoncePrefix [4]byte
	recvNoncePrefix [4]byte
}

func NewAgent(socketPath, relayBaseURL, macName, statePath string) (*Agent, error) {
	if relayBaseURL == "" {
		relayBaseURL = defaultRelayURL
	}
	if macName == "" {
		macName = "Mac"
	}
	if socketPath == "" {
		socketPath = defaultSocketPath()
	}
	if statePath == "" {
		statePath = defaultStatePath()
	}
	state, err := LoadState(statePath)
	if err != nil {
		return nil, err
	}
	agent := &Agent{
		socketPath:   socketPath,
		relayBaseURL: relayBaseURL,
		macName:      macName,
		statePath:    statePath,
		state:        state,
		sendSeq:      1,
		relayStatus:  "connecting",
		// Push-eligible until the app proves it is foreground: assuming
		// "foreground" at startup meant an agent (re)start while the phone
		// was locked in a pocket suppressed every push until the app next
		// connected. The worst case of "background" is a duplicate banner
		// during the brief window before the first clientState frame.
		currentClientAppState:   "background",
		currentClientStreamMode: "full",
		notifiedApprovalIDs:     map[string]time.Time{},
		notifiedPromptIDs:       map[string]time.Time{},
		notifiedEventKeys:       map[string]time.Time{},
		pendingApprovals:        map[string]ApprovalNotificationPayload{},
		pendingPrompts:          map[string]RemoteInteractivePrompt{},
	}
	if err := validateRelayIdentity(state); err != nil {
		return nil, err
	}
	agent.credentialsPath = os.Getenv("CHAU7_REMOTE_CREDENTIALS")
	if agent.credentialsPath == "" {
		agent.credentialsPath = relayCredentialsPath(statePath)
	}
	if _, err := agent.currentRelayCredentials(); err != nil {
		return nil, err
	}

	agent.refreshPairingCode()
	return agent, nil
}

func (a *Agent) Run(ctx context.Context) error {
	var wg sync.WaitGroup
	wg.Add(2)
	go func() {
		defer wg.Done()
		a.ipcLoop(ctx)
	}()
	go func() {
		defer wg.Done()
		a.relayLoop(ctx)
	}()
	ticker := time.NewTicker(30 * time.Second)
	defer ticker.Stop()

	for {
		select {
		case <-ctx.Done():
			// Wait for goroutines to finish before returning
			wg.Wait()
			return nil
		case <-ticker.C:
			a.pairingMu.Lock()
			expired := time.Now().After(a.pairingExpires)
			a.pairingMu.Unlock()
			if expired {
				a.refreshPairingCode()
				a.sendPairingInfo()
			}
		}
	}
}

func generateKeyPair() ([]byte, []byte, error) {
	priv := make([]byte, 32)
	if _, err := rand.Read(priv); err != nil {
		return nil, nil, err
	}
	pub, err := curve25519.X25519(priv, curve25519.Basepoint)
	if err != nil {
		return nil, nil, err
	}
	return priv, pub, nil
}

func (a *Agent) ipcLoop(ctx context.Context) {
	backoff := time.Second
	const maxBackoff = 30 * time.Second
	for {
		if ctx.Err() != nil {
			return
		}
		conn, err := net.DialUnix("unix", nil, &net.UnixAddr{Name: a.socketPath, Net: "unix"})
		if err != nil {
			log.Printf("ipc connect: %v (retry in %v)", err, backoff)
			select {
			case <-time.After(backoff):
			case <-ctx.Done():
				return
			}
			backoff = min(backoff*2, maxBackoff)
			continue
		}
		backoff = time.Second // Reset on successful connect
		a.ipcMu.Lock()
		a.ipcConn = conn
		a.ipcMu.Unlock()
		a.announceIPCConnection()
		a.readIPC(ctx, conn)
		a.ipcMu.Lock()
		a.ipcConn = nil
		a.ipcMu.Unlock()
		if ctx.Err() != nil {
			return
		}
		log.Printf("ipc disconnected, reconnecting in %v", time.Second)
		select {
		case <-time.After(time.Second):
		case <-ctx.Done():
			return
		}
	}
}

// announceIPCConnection publishes both durable pairing information and the
// helper's current relay-session state. The helper can survive a Chau7 app
// crash, so a newly reconnected IPC consumer must be caught up to an already
// ready phone session; otherwise the Mac never sends its initial tab state.
func (a *Agent) announceIPCConnection() {
	a.sendPairingInfo()
	a.sendRelayStatus()

	a.sessionMu.Lock()
	ready := a.sessionReady
	a.sessionMu.Unlock()
	status := "disconnected"
	if ready {
		status = "ready"
	}
	a.sendSessionStatus(status)
	lifecycleLog.Printf("ipc connected: replayed relay and session status %s", status)
}

func (a *Agent) readIPC(ctx context.Context, conn *net.UnixConn) {
	// When the context is cancelled, unblock the blocking io.ReadFull by
	// setting a past deadline on the connection. Scoped to this connection via
	// `done` so it exits on a normal disconnect instead of leaking one goroutine
	// per reconnect for the process lifetime.
	done := make(chan struct{})
	defer close(done)
	go func() {
		select {
		case <-ctx.Done():
			_ = conn.SetReadDeadline(time.Now())
		case <-done:
		}
	}()

	reader := bufio.NewReader(conn)
	for {
		if ctx.Err() != nil {
			return
		}
		frame, err := readIPCFrame(reader)
		if err != nil {
			if ctx.Err() == nil {
				log.Printf("ipc read: %v", err)
			}
			return
		}
		a.handleIPCFrame(ctx, frame)
	}
}

func (a *Agent) relayLoop(ctx context.Context) {
	backoff := 2 * time.Second
	const maxBackoff = 60 * time.Second
	for {
		if ctx.Err() != nil {
			return
		}
		url := a.relayConnectURL()
		options, err := a.relayDialOptions()
		var conn *websocket.Conn
		var response *http.Response
		if err == nil {
			conn, response, err = websocket.Dial(ctx, url, options) //nolint:bodyclose // coder/websocket Dial explicitly owns resp.Body
		} else {
			a.sendCredentialError(err)
		}
		if err != nil {
			if ctx.Err() != nil {
				return
			}
			a.updateRelayStatus("reconnecting", backoff)
			status := 0
			if response != nil {
				status = response.StatusCode
			}
			kind := relayDisconnectKind(err)
			if options == nil {
				kind = "configuration"
			} else if status != 0 {
				kind = "handshake"
			}
			log.Printf("relay connect: kind=%s http_status=%d (retry in %v)", kind, status, backoff)
			select {
			case <-time.After(backoff):
			case <-ctx.Done():
				return
			}
			backoff = min(backoff*2, maxBackoff)
			continue
		}
		backoff = 2 * time.Second // Reset on successful connect
		// The library default (32 KiB) closes the connection on a large paste.
		conn.SetReadLimit(maxRelayFrameSize)
		a.wsMu.Lock()
		a.wsConn = conn
		a.wsMu.Unlock()
		a.updateRelayStatus("connected", 0)
		a.resetSession()
		// A phone removed while the agent was stopped is cut off from here.
		a.relayWork(func() { a.syncRelayPhones(ctx) })
		a.stateMu.Lock()
		hasPaired := a.state.HasPairedDevices()
		a.stateMu.Unlock()
		if hasPaired {
			if err := a.sendHello(ctx); err != nil {
				log.Printf("send hello: %v", err)
			}
		}
		// Register the share code again: the relay forgets it when the
		// Mac's connection ends.
		if share := a.viewerHub().relayConnected(); share != nil {
			share.Seq = a.nextSeq()
			a.sendToRelay(ctx, share)
		}
		connectedAt := time.Now()
		readErr := a.readRelay(ctx, conn, relayPingInterval, relayPongTimeout)
		a.wsMu.Lock()
		a.wsConn = nil
		a.wsMu.Unlock()
		a.resetSession()
		if ctx.Err() != nil {
			return
		}
		a.updateRelayStatus("reconnecting", 2*time.Second)
		a.dispatchViewerFrames(ctx, a.viewerHub().relayLost())
		a.sendSessionStatus("disconnected")
		log.Printf("relay disconnected: kind=%s close_code=%d connected_for=%v; reconnecting in %v", relayDisconnectKind(readErr), websocket.CloseStatus(readErr), time.Since(connectedAt).Round(time.Second), 2*time.Second)
		select {
		case <-time.After(2 * time.Second):
		case <-ctx.Done():
			return
		}
	}
}

// Do not log the remote close reason: it is peer-controlled and may contain
// sensitive data. A bounded classification and close code are enough to
// distinguish cancellation, timeouts, protocol closes and transport failures.
func relayDisconnectKind(err error) string {
	if errors.Is(err, context.Canceled) {
		return "cancelled"
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return "timeout"
	}
	if websocket.CloseStatus(err) != -1 {
		return "websocket_close"
	}
	var networkError net.Error
	if errors.As(err, &networkError) && networkError.Timeout() {
		return "timeout"
	}
	var dnsError *net.DNSError
	switch {
	case errors.As(err, &dnsError):
		return "dns"
	case errors.Is(err, io.EOF), errors.Is(err, io.ErrUnexpectedEOF):
		return "eof"
	default:
		return "transport_error"
	}
}

func (a *Agent) readRelay(parent context.Context, conn *websocket.Conn, interval, timeout time.Duration) error {
	// Ping waits for Read to process the pong. Tie the two to this connection
	// only, and join the ticker before the next connection can be installed.
	ctx, cancel := context.WithCancelCause(parent)
	done := make(chan struct{})
	go func() {
		defer close(done)
		ticker := time.NewTicker(interval)
		defer ticker.Stop()
		for {
			select {
			case <-ctx.Done():
				return
			case <-ticker.C:
				pingCtx, stop := context.WithTimeout(ctx, timeout)
				err := conn.Ping(pingCtx)
				stop()
				if err != nil {
					cancel(err)
					return
				}
			}
		}
	}()
	defer func() {
		cancel(nil)
		<-done
	}()
	for {
		_, data, err := conn.Read(ctx)
		if err != nil {
			if cause := context.Cause(ctx); cause != nil {
				return cause
			}
			return err
		}
		frame, err := protocol.DecodeFrame(data)
		if err != nil {
			log.Printf("decode frame: %v", err)
			continue
		}
		a.handleRelayFrame(ctx, frame)
	}
}

// viewerHub returns the read-only viewer state (created on first use).
func (a *Agent) viewerHub() *viewerHub {
	a.viewersOnce.Do(func() {
		if a.viewers == nil {
			a.viewers = newViewerHub()
		}
	})
	return a.viewers
}

func (a *Agent) dispatchViewerFrames(ctx context.Context, out viewerFrames) {
	for _, f := range out.toRelay {
		f.Seq = a.nextSeq()
		a.sendToRelay(ctx, f)
	}
	for _, f := range out.toIPC {
		f.Seq = a.nextSeq()
		a.sendToIPC(f)
	}
}

func (a *Agent) handleIPCFrame(ctx context.Context, frame *protocol.Frame) {
	// Approved viewers get a cleartext copy of the live frames, whatever the
	// phone's stream mode is. Only Chau7 Next approves viewers.
	for _, viewerFrame := range a.viewerHub().liveCopies(frame) {
		viewerFrame.Seq = a.nextSeq()
		a.sendToRelay(ctx, viewerFrame)
	}
	switch frame.Type {
	case protocol.TypeViewerShare:
		a.dispatchViewerFrames(ctx, a.viewerHub().share(frame.Payload))
	case protocol.TypeViewerDecision:
		a.dispatchViewerFrames(ctx, a.viewerHub().decide(frame.Payload))
	case protocol.TypeViewerLeave:
		a.dispatchViewerFrames(ctx, a.viewerHub().leaveFromApp(frame.Payload))
	case protocol.TypeApprovalRequest:
		if a.isSessionReady() {
			a.sendEncryptedToRelay(ctx, frame)
		}
		payload := frame.Payload
		a.relayWork(func() {
			a.updatePendingApproval(ctx, payload)
			a.handleApprovalRequestForPush(ctx, payload)
		})
	case protocol.TypeApprovalResult:
		if a.isSessionReady() {
			a.sendEncryptedToRelay(ctx, frame)
		}
		var result ApprovalResponsePayload
		if err := json.Unmarshal(frame.Payload, &result); err == nil {
			a.relayWork(func() { a.clearPendingApproval(ctx, result.RequestID) })
		}
	case protocol.TypeInteractivePromptList:
		if a.isSessionReady() {
			a.sendEncryptedToRelay(ctx, frame)
		}
		payload := frame.Payload
		a.relayWork(func() {
			a.replacePendingPrompts(ctx, payload)
			a.handleInteractivePromptListForPush(ctx, payload)
		})
	case protocol.TypeNotificationEvent:
		if a.isSessionReady() {
			a.sendEncryptedToRelay(ctx, frame)
		}
		payload := frame.Payload
		a.relayWork(func() { a.handleNotificationEventForPush(ctx, payload) })
	case protocol.TypeError:
		// The app's refusal of an input; the phone must hear about it.
		if a.isSessionReady() {
			a.sendEncryptedToRelay(ctx, frame)
		}
	case protocol.TypeTabList, protocol.TypeOutput, protocol.TypeSnapshot,
		protocol.TypeTerminalGridSnapshot, protocol.TypeTerminalSize,
		protocol.TypeActivityState,
		protocol.TypeActivityCleared:
		if a.shouldForwardLiveFrames() {
			a.sendEncryptedToRelay(ctx, frame)
		}
	case protocol.TypeCachedTabList:
		// Tab titles and directories are session content: encrypted like the
		// live tab list, never in cleartext through the relay.
		if a.shouldForwardLiveFrames() {
			a.sendEncryptedToRelay(ctx, frame)
		}
	case protocol.TypePing:
		if a.isSessionReady() {
			a.sendEncryptedToRelay(ctx, &protocol.Frame{
				Version: 1,
				Type:    protocol.TypePong,
				TabID:   frame.TabID,
				Payload: frame.Payload,
			})
		}
	default:
		log.Printf("ipc: unhandled frame type 0x%02x", frame.Type)
	}
}

func (a *Agent) handleRelayFrame(ctx context.Context, frame *protocol.Frame) {
	wasEncrypted := frame.Flags&protocol.FlagEncrypted != 0
	if wasEncrypted {
		payload, err := a.decryptPayload(frame)
		if err != nil {
			log.Printf("decrypt: %v", err)
			return
		}
		frame.Payload = payload
		frame.Flags &^= protocol.FlagEncrypted
	}

	switch frame.Type {
	case protocol.TypeHello:
		a.handleHello(ctx, frame.Payload)
	case protocol.TypeViewerJoin, protocol.TypeViewerLeave:
		// Viewer frames come from the relay in cleartext, never encrypted.
		if wasEncrypted {
			return
		}
		if frame.Type == protocol.TypeViewerJoin {
			a.dispatchViewerFrames(ctx, a.viewerHub().join(frame.Payload))
		} else {
			a.dispatchViewerFrames(ctx, a.viewerHub().leaveFromRelay(frame.Payload))
		}
	case protocol.TypePairRequest:
		a.handlePairRequest(ctx, frame.Payload)
	case protocol.TypeSessionReady:
		if requiresEncryptedRelayFrame(frame.Type) && !wasEncrypted {
			return
		}
		// This frame decrypted under keys derived from the claimed ios_pub, so
		// the sender holds the matching private key. Only now is it safe to
		// make that identity permanently trusted.
		if !a.confirmPendingPair() {
			a.resetSession()
			a.sendSessionStatus("pairing_failed")
			return
		}
		a.sessionMu.Lock()
		a.sessionReady = true
		a.sessionMu.Unlock()
		lifecycleLog.Printf("session ready: encrypted epoch confirmed by iOS")
		a.sendToIPC(&protocol.Frame{
			Version: 1,
			Type:    protocol.TypeSessionReady,
			Seq:     a.nextSeq(),
			Payload: frame.Payload,
		})
		a.sendSessionStatus("ready")
		a.relayWork(func() { a.issuePhoneCredential(ctx) })
	case protocol.TypeClientState:
		if requiresEncryptedRelayFrame(frame.Type) && !wasEncrypted {
			return
		}
		a.handleClientStateFrame(ctx, frame.Payload)
		a.sendToIPC(frame)
	case protocol.TypeTabSwitch, protocol.TypeInput, protocol.TypeKeyInput,
		protocol.TypeCheckpointRequest, protocol.TypeInteractivePromptResponse, protocol.TypePaneInput,
		protocol.TypeTerminalViewport,
		protocol.TypeRemoteTelemetry, protocol.TypeApprovalResponse:
		if requiresEncryptedRelayFrame(frame.Type) && !wasEncrypted {
			return
		}
		// For receipt-aware peers the Mac clears the pending copy with its result.
		a.sendToIPC(frame)
		if frame.Type == protocol.TypeApprovalResponse {
			var response ApprovalResponsePayload
			if err := json.Unmarshal(frame.Payload, &response); err == nil && !response.ExpectsResult {
				a.relayWork(func() { a.clearPendingApproval(ctx, response.RequestID) })
			}
		}
	case protocol.TypePing:
		a.sendEncryptedToRelay(ctx, &protocol.Frame{
			Version: 1,
			Type:    protocol.TypePong,
			TabID:   frame.TabID,
			Payload: frame.Payload,
		})
	case protocol.TypeRelayAck:
		// Meant for the relay; one that predates acknowledgements forwards it.
	default:
		log.Printf("relay: unhandled frame type 0x%02x (encrypted=%v)", frame.Type, wasEncrypted)
	}
}

func requiresEncryptedRelayFrame(frameType uint8) bool {
	switch frameType {
	case protocol.TypeSessionReady,
		protocol.TypeClientState,
		protocol.TypeTabSwitch,
		protocol.TypeInput,
		protocol.TypeKeyInput,
		protocol.TypeInteractivePromptResponse,
		protocol.TypePaneInput,
		protocol.TypeTerminalViewport,
		protocol.TypeCheckpointRequest,
		protocol.TypeRemoteTelemetry,
		protocol.TypeApprovalResponse:
		return true
	default:
		return false
	}
}

func (a *Agent) handleClientStateFrame(ctx context.Context, payload []byte) {
	var statePayload RemoteClientStatePayload
	if err := json.Unmarshal(payload, &statePayload); err != nil {
		log.Printf("client state: unmarshal: %v", err)
		return
	}

	a.clientStateMu.Lock()
	wasEligible := a.currentClientAppState != "foreground" || a.currentClientStreamMode == "approvals_only"
	a.currentClientAppState = statePayload.AppState
	a.currentClientStreamMode = statePayload.StreamMode
	nowEligible := a.currentClientAppState != "foreground" || a.currentClientStreamMode == "approvals_only"
	a.clientStateMu.Unlock()

	a.sessionMu.Lock()
	pairedDeviceID := a.currentPeerID
	deviceName := a.currentPeerName
	a.sessionMu.Unlock()

	// Only the in-memory state above decides what is forwarded next. The
	// state file and the relay's push registration follow in the background.
	a.relayWork(func() {
		a.recordClientState(ctx, statePayload, pairedDeviceID, deviceName, nowEligible && !wasEligible)
	})
}

func (a *Agent) recordClientState(
	ctx context.Context,
	statePayload RemoteClientStatePayload,
	pairedDeviceID, deviceName string,
	becameEligibleForPush bool,
) {
	// The client just moved to background / approvals-only: alert about anything
	// already pending, since no fresh approval or prompt-list frame will arrive
	// to trigger a push while it sits idle in the background.
	if becameEligibleForPush {
		a.flushPendingPushNotifications(ctx)
	}
	if pairedDeviceID == "" {
		return
	}

	a.stateMu.Lock()
	device := a.state.UpdatePushRegistration(
		pairedDeviceID,
		statePayload.PushToken,
		statePayload.PushTopic,
		statePayload.PushEnvironment,
		statePayload.NotificationsAuthorized,
	)
	if device != nil {
		device.Name = deviceName
		if err := SaveState(a.statePath, a.state); err != nil {
			log.Printf("client state: save state: %v", err)
		}
	}
	a.stateMu.Unlock()

	a.registerPushToken(ctx, pairedDeviceID, deviceName, statePayload)
}

// relayWork runs fn after everything queued before it, off the frame loops.
func (a *Agent) relayWork(fn func()) {
	a.relayWorkOnce.Do(func() {
		a.relayWorkCh = make(chan func(), relayWorkBacklog)
		go func() {
			for work := range a.relayWorkCh {
				work()
			}
		}()
	})
	select {
	case a.relayWorkCh <- fn:
	default:
		log.Printf("relay work: backlog full, dropped one request")
	}
}

// waitForRelayWork returns once everything queued so far has run.
func (a *Agent) waitForRelayWork() {
	done := make(chan struct{})
	a.relayWork(func() { close(done) })
	<-done
}

func (a *Agent) shouldForwardLiveFrames() bool {
	if !a.isSessionReady() {
		return false
	}
	a.clientStateMu.Lock()
	defer a.clientStateMu.Unlock()
	return a.currentClientStreamMode != "approvals_only"
}

func (a *Agent) isSessionReady() bool {
	a.sessionMu.Lock()
	defer a.sessionMu.Unlock()
	return a.crypto != nil && a.sessionReady
}

func (a *Agent) shouldNotifyClientViaPush() bool {
	a.clientStateMu.Lock()
	defer a.clientStateMu.Unlock()
	return a.currentClientAppState != "foreground" || a.currentClientStreamMode == "approvals_only"
}

func (a *Agent) handlePairRequest(ctx context.Context, payload []byte) {
	var request PairRequestPayload
	if err := json.Unmarshal(payload, &request); err != nil {
		log.Printf("pair request: unmarshal: %v", err)
		return
	}

	a.pairingMu.Lock()
	if time.Now().Before(a.pairingLockoutEnd) {
		a.pairingMu.Unlock()
		a.sendPairReject(ctx, "rate_limited")
		return
	}
	a.pairingMu.Unlock()

	if reason := a.pairRequestRejection(request, time.Now()); reason != "" {
		a.pairingMu.Lock()
		a.pairingAttempts++
		if a.pairingAttempts >= 5 {
			a.pairingLockoutEnd = time.Now().Add(60 * time.Second)
			a.pairingAttempts = 0
			log.Printf("pair request: too many failures, locked out for 60s")
		}
		a.pairingMu.Unlock()
		a.sendPairReject(ctx, reason)
		return
	}

	if _, err := validatedIOSPublicKey(request.IOSPub); err != nil {
		log.Printf("pair request: invalid ios public key: %v", err)
		a.sendPairReject(ctx, "invalid_ios_pub")
		return
	}

	a.pairingMu.Lock()
	a.pairingAttempts = 0
	a.pairingMu.Unlock()

	a.sessionMu.Lock()
	peerKeyChanged := a.currentIOSPub != "" && a.currentIOSPub != request.IOSPub
	if peerKeyChanged {
		a.crypto = nil
		a.iosNonce = nil
		a.sessionReady = false
		a.maxReceivedSeq = 0
	}
	a.sessionMu.Unlock()
	if peerKeyChanged {
		a.resetSessionEpochState()
		a.sendSessionStatus("disconnected")
		log.Printf("pair request: invalidated crypto for changed iOS identity")
	}

	// Do NOT persist the claimed identity yet. PAIR_REQUEST is an unencrypted
	// frame that the relay relays verbatim, so `request.IOSPub` is attacker-
	// chosen: a hostile relay can replay the code it just observed together with
	// a key pair of its own. Persisting here handed that key permanent trusted
	// status, and a later PAIR_REQUEST could replay the *legitimate* pub key to
	// hijack an already-trusted identity. Persisting only after the peer proves
	// possession (confirmPendingPair) closes both.
	a.setPendingPair(request.IOSName, request.IOSPub)
	a.sessionMu.Lock()
	a.currentIOSPub = request.IOSPub
	a.currentPeerID = ""
	a.currentPeerName = request.IOSName
	a.sessionMu.Unlock()

	accept := PairAcceptPayload{
		DeviceID: a.state.DeviceID,
		MacPub:   a.state.MacPublicKey,
		MacName:  a.macName,
	}
	data, err := json.Marshal(accept)
	if err != nil {
		log.Printf("pair request: marshal accept: %v", err)
		return
	}
	a.sendToRelay(ctx, &protocol.Frame{
		Version: 1,
		Type:    protocol.TypePairAccept,
		Seq:     a.nextSeq(),
		Payload: data,
	})
	// Pairing authenticates long-lived identities; the HELLO nonce pair owns
	// the crypto epoch. Re-send the current Mac nonce instead of rotating it on
	// every fallback request, making retries idempotent and preserving any
	// already-matching provisional session.
	if err := a.sendCurrentHello(ctx); err != nil {
		log.Printf("pair request: send hello: %v", err)
	}
	if a.establishSession() {
		a.sendSessionReadyToRelay(ctx)
	} else {
		a.sessionMu.Lock()
		hasCrypto := a.crypto != nil
		a.sessionMu.Unlock()
		if hasCrypto {
			a.sendSessionReadyToRelay(ctx)
		}
	}
}

// pairingProof binds a pair request to the QR that was scanned. The key never
// leaves the QR and the Mac, so a relay that forwards the request can neither
// read a reusable secret from it nor swap in a key of its own: the proof covers
// the iOS public key it would have to replace.
func pairingProof(key []byte, deviceID, iosPub, code string) string {
	mac := hmac.New(sha256.New, key)
	mac.Write([]byte("chau7-pair-v2\x00" + deviceID + "\x00" + iosPub + "\x00" + code))
	return base64.StdEncoding.EncodeToString(mac.Sum(nil))
}

// pairRequestRejection returns "" when the request may proceed, otherwise the
// PAIR_REJECT reason. A phone the Mac already trusts needs no proof: it still
// has to complete the handshake with its private key.
func (a *Agent) pairRequestRejection(request PairRequestPayload, now time.Time) string {
	a.stateMu.Lock()
	known := a.state.FindPairedDeviceByPublicKey(request.IOSPub) != nil
	a.stateMu.Unlock()
	if known {
		return ""
	}
	if request.PairingProof == "" {
		if request.PairingCode != "" {
			// A phone from before the proof. Its code crossed the relay in
			// cleartext, so it cannot be honoured.
			return "update_required"
		}
		return "invalid_code"
	}
	a.pairingMu.Lock()
	key := a.pairingKey
	code := a.pairingCode
	live := now.Before(a.pairingExpires)
	a.pairingMu.Unlock()
	if len(key) == 0 || !live {
		return "expired_code"
	}
	want := pairingProof(key, a.state.DeviceID, request.IOSPub, code)
	if !hmac.Equal([]byte(want), []byte(request.PairingProof)) {
		return "invalid_code"
	}
	return ""
}

func (a *Agent) setPendingPair(name, pub string) {
	a.pendingPairMu.Lock()
	a.pendingPair = &pendingPair{iosName: name, iosPub: pub, claimedAt: time.Now()}
	a.pendingPairMu.Unlock()
}

// pendingPairHasFingerprint reports whether fp belongs to the identity a pair
// request claimed and has not yet proven or abandoned.
func (a *Agent) pendingPairHasFingerprint(fp string) bool {
	a.pendingPairMu.Lock()
	defer a.pendingPairMu.Unlock()
	if a.pendingPair == nil || fp == "" || time.Since(a.pendingPair.claimedAt) > pendingPairTTL {
		return false
	}
	raw, err := base64.StdEncoding.DecodeString(a.pendingPair.iosPub)
	return err == nil && fingerprintBytes(raw) == fp
}

func (a *Agent) clearPendingPair() {
	a.pendingPairMu.Lock()
	a.pendingPair = nil
	a.pendingPairMu.Unlock()
}

// confirmPendingPair persists a claimed iOS identity, but only once the peer
// has demonstrated it holds the private key for it. It is called when an
// encrypted SESSION_READY is admitted: those frames are decrypted with session
// keys derived from X25519(macPriv, iosPub), so only the holder of ios_priv can
// produce one. Until this succeeds nothing about the peer is written to disk.
//
// Pairing stays long-lived: after the first confirmation the public key is
// stored permanently, and later reconnects are authorised by that stored key,
// so the pairing code is needed exactly once and never re-entered.
func (a *Agent) confirmPendingPair() bool {
	a.pendingPairMu.Lock()
	pending := a.pendingPair
	a.pendingPair = nil
	a.pendingPairMu.Unlock()
	if pending == nil {
		return true
	}
	if time.Since(pending.claimedAt) > pendingPairTTL {
		log.Printf("pair request: discarding stale provisional identity")
		return false
	}
	// Only confirm the identity the live session actually proved. If the peer
	// changed mid-handshake, the proof belongs to the other key.
	a.sessionMu.Lock()
	provedPub := a.currentIOSPub
	a.sessionMu.Unlock()
	if provedPub != pending.iosPub {
		log.Printf("pair request: refusing to persist identity not proved by handshake")
		return false
	}

	a.stateMu.Lock()
	// A repair handshake for a persisted identity grants no new trust. Do not
	// make reconnect depend on rewriting that identity or its display name.
	if device := a.state.FindPairedDeviceByPublicKey(pending.iosPub); device != nil {
		a.setCurrentPeer(device)
		a.stateMu.Unlock()
		return true
	}
	candidate := *a.state
	candidate.PairedDevices = append([]PairedDevice(nil), a.state.PairedDevices...)
	device, err := candidate.UpsertPairedDevice(pending.iosName, pending.iosPub, time.Now())
	if err != nil {
		a.stateMu.Unlock()
		log.Printf("pair request: upsert paired device: %v", err)
		return false
	}
	if err := SaveState(a.statePath, &candidate); err != nil {
		a.stateMu.Unlock()
		log.Printf("pair request: save state: %v", err)
		return false
	}
	*a.state = candidate
	a.setCurrentPeer(device)
	a.stateMu.Unlock()
	log.Printf("pair request: trusted iOS identity after encrypted handshake proof")
	// The code admitted this new identity; it must not admit another.
	a.refreshPairingCode()
	a.sendPairingInfo()
	return true
}

func (a *Agent) setCurrentPeer(device *PairedDevice) {
	if device == nil {
		return
	}
	a.sessionMu.Lock()
	a.currentIOSPub = device.IOSPublicKey
	a.currentPeerID = device.ID
	a.currentPeerName = device.Name
	a.sessionMu.Unlock()
}

func validatedIOSPublicKey(pubKey string) ([]byte, error) {
	if pubKey == "" {
		return nil, errors.New("missing ios public key")
	}
	rawKey, err := base64.StdEncoding.DecodeString(pubKey)
	if err != nil {
		return nil, err
	}
	if len(rawKey) != 32 || isLowOrderPoint(rawKey) {
		return nil, fmt.Errorf("invalid ios public key (len=%d)", len(rawKey))
	}
	return rawKey, nil
}

func (a *Agent) handleHello(ctx context.Context, payload []byte) {
	var hello HelloPayload
	if err := json.Unmarshal(payload, &hello); err != nil {
		log.Printf("hello: unmarshal: %v", err)
		return
	}
	nonce, err := base64.StdEncoding.DecodeString(hello.Nonce)
	if err != nil {
		log.Printf("hello: nonce decode: %v", err)
		return
	}
	if hello.Role == "ios" {
		a.stateMu.Lock()
		device := a.state.FindPairedDeviceByFingerprint(hello.PubKeyFP)
		a.stateMu.Unlock()
		if device != nil {
			a.setCurrentPeer(device)
		} else {
			a.sessionMu.Lock()
			hasTrustedPeer := a.currentIOSPub != ""
			a.sessionMu.Unlock()
			// The identity a pairing code just admitted is not persisted until
			// it proves its key, yet its HELLO must be accepted or the pairing
			// can never complete while another identity is current.
			if hasTrustedPeer && !a.pendingPairHasFingerprint(hello.PubKeyFP) {
				log.Printf("hello: ignored unrecognized iOS identity while a trusted session is active")
				return
			}
		}
	}

	a.sessionMu.Lock()
	sameNonce := bytes.Equal(a.iosNonce, nonce)
	hadCrypto := a.crypto != nil
	if hadCrypto && !sameNonce {
		// A newly launched iOS client owns a fresh nonce while the Mac relay
		// socket can outlive the old app process. Retire that stale epoch but
		// preserve the Mac nonce and paired identity; the changed iOS nonce is
		// sufficient to derive a distinct key. Repeated HELLOs with the same
		// nonce are idempotent and never reset sequence state.
		a.crypto = nil
		a.sessionReady = false
		a.maxReceivedSeq = 0
	}
	a.iosNonce = append(a.iosNonce[:0], nonce...)
	hasMacNonce := len(a.macNonce) != 0
	a.sessionMu.Unlock()

	if hadCrypto && !sameNonce {
		a.resetSessionEpochState()
		a.sendSessionStatus("disconnected")
		lifecycleLog.Printf("session rekey: accepted fresh iOS HELLO nonce")
	}

	var helloErr error
	if hasMacNonce {
		helloErr = a.sendCurrentHello(ctx)
	} else {
		helloErr = a.sendHello(ctx)
	}
	if helloErr != nil {
		log.Printf("hello: send Mac hello: %v", helloErr)
		return
	}

	if hadCrypto && sameNonce {
		// The peer may have missed SESSION_READY. Re-sending it is safe and
		// lets a duplicate HELLO finish the same epoch without rotating keys.
		a.sendSessionReadyToRelay(ctx)
		return
	}
	if a.establishSession() {
		a.sendSessionReadyToRelay(ctx)
	}
}

func (a *Agent) sendHello(ctx context.Context) error {
	macNonce := make([]byte, 16)
	if _, err := rand.Read(macNonce); err != nil {
		return err
	}
	a.sessionMu.Lock()
	a.macNonce = append(a.macNonce[:0], macNonce...)
	a.sessionMu.Unlock()
	return a.sendHelloWithNonce(ctx, macNonce)
}

func (a *Agent) sendCurrentHello(ctx context.Context) error {
	a.sessionMu.Lock()
	macNonce := append([]byte(nil), a.macNonce...)
	a.sessionMu.Unlock()
	if len(macNonce) == 0 {
		return a.sendHello(ctx)
	}
	return a.sendHelloWithNonce(ctx, macNonce)
}

func (a *Agent) sendHelloWithNonce(ctx context.Context, macNonce []byte) error {
	fp := fingerprint(a.state.MacPublicKey)
	payload := HelloPayload{
		DeviceID:   a.state.DeviceID,
		Role:       "mac",
		Nonce:      base64.StdEncoding.EncodeToString(macNonce),
		PubKeyFP:   fp,
		AppVersion: "0.1.0",
	}
	data, err := json.Marshal(payload)
	if err != nil {
		return fmt.Errorf("marshal hello: %w", err)
	}

	a.sendToRelay(ctx, &protocol.Frame{
		Version: 1,
		Type:    protocol.TypeHello,
		Seq:     a.nextSeq(),
		Payload: data,
	})
	return nil
}

func isLowOrderPoint(key []byte) bool {
	lowOrder := [][]byte{
		make([]byte, 32), // all zeros
		{1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0}, // identity
	}
	for _, lo := range lowOrder {
		if len(key) == len(lo) {
			match := true
			for i := range key {
				if key[i] != lo[i] {
					match = false
					break
				}
			}
			if match {
				return true
			}
		}
	}
	return false
}

func (a *Agent) establishSession() bool {
	a.sessionMu.Lock()
	if a.crypto != nil {
		a.sessionMu.Unlock()
		return false
	}
	if len(a.macNonce) == 0 || len(a.iosNonce) == 0 {
		a.sessionMu.Unlock()
		return false
	}
	iosPub, err := validatedIOSPublicKey(a.currentIOSPub)
	if err != nil {
		a.sessionMu.Unlock()
		log.Printf("establish session: ios public key: %v", err)
		return false
	}
	macPriv, err := a.state.MacPrivateKeyBytes()
	if err != nil {
		a.sessionMu.Unlock()
		log.Printf("establish session: mac private key: %v", err)
		return false
	}
	shared, err := curve25519.X25519(macPriv, iosPub)
	if err != nil {
		a.sessionMu.Unlock()
		log.Printf("establish session: x25519: %v", err)
		return false
	}
	// Verify the shared secret is not all zeros (low-order point attack).
	allZero := true
	for _, b := range shared {
		if b != 0 {
			allZero = false
			break
		}
	}
	if allZero {
		a.sessionMu.Unlock()
		log.Printf("establish session: all-zero shared secret (low-order iOS public key)")
		return false
	}
	crypto, err := newCryptoSession(shared, a.macNonce, a.iosNonce)
	if err != nil {
		a.sessionMu.Unlock()
		log.Printf("establish session: crypto: %v", err)
		return false
	}
	a.crypto = crypto
	// Ready means both peers confirmed this epoch. Key derivation alone is
	// provisional until an encrypted iOS SESSION_READY is admitted.
	a.sessionReady = false
	peerID := a.currentPeerID
	a.sessionMu.Unlock()
	if peerID != "" {
		a.stateMu.Lock()
		if device := a.state.MarkPairedDeviceConnected(peerID, time.Now()); device != nil {
			if err := SaveState(a.statePath, a.state); err != nil {
				log.Printf("establish session: save state: %v", err)
			}
			a.setCurrentPeer(device)
		}
		a.stateMu.Unlock()
	}
	return true
}

func (a *Agent) sendSessionReadyToRelay(ctx context.Context) {
	a.sessionMu.Lock()
	hasCrypto := a.crypto != nil
	a.sessionMu.Unlock()
	if !hasCrypto {
		return
	}
	sessionID := make([]byte, 8)
	if _, err := rand.Read(sessionID); err != nil {
		log.Fatalf("crypto/rand failed: %v", err)
	}
	ready := SessionReadyPayload{
		SessionID: base64.StdEncoding.EncodeToString(sessionID),
	}
	data, err := json.Marshal(ready)
	if err != nil {
		log.Printf("establish session: marshal session ready: %v", err)
		return
	}
	frame := &protocol.Frame{
		Version: 1,
		Type:    protocol.TypeSessionReady,
		Payload: data,
	}
	a.sendEncryptedToRelay(ctx, frame)
}

func (a *Agent) resetSession() {
	a.sessionMu.Lock()
	a.crypto = nil
	a.macNonce = nil
	a.iosNonce = nil
	a.currentIOSPub = ""
	a.currentPeerID = ""
	a.currentPeerName = ""
	a.sessionReady = false
	a.maxReceivedSeq = 0
	a.sessionMu.Unlock()

	a.resetSessionEpochState()
}

// resetSessionEpochState invalidates state derived from one crypto epoch while
// leaving relay/IPC transports and long-lived pairing identity untouched.
// It is shared by full relay resets and in-place iOS rekeys.
func (a *Agent) resetSessionEpochState() {
	// A provisional identity belongs to the epoch that was just torn down.
	// Keeping it would let a later SESSION_READY in an unrelated epoch promote
	// a key the current handshake never proved.
	a.clearPendingPair()

	a.pendingStateMu.Lock()
	a.sessionEpoch = newSessionEpoch()
	a.stateVersion = 0
	a.pendingStateMu.Unlock()

	// The crypto session is gone, so any clientState it carried is stale:
	// fall back to push-eligible rather than trusting a dead session's
	// "foreground" (a force-quit app never says goodbye).
	a.clientStateMu.Lock()
	a.currentClientAppState = "background"
	a.clientStateMu.Unlock()
}

// newSessionEpoch returns a random identifier for one agent session
// generation (8 random bytes, hex). Uniqueness across restarts is what
// matters, not cryptographic strength.
func newSessionEpoch() string {
	var b [8]byte
	if _, err := rand.Read(b[:]); err != nil {
		return fmt.Sprintf("epoch-%d", time.Now().UnixNano())
	}
	return hex.EncodeToString(b[:])
}

func newCryptoSession(shared, nonceMac, nonceIOS []byte) (*cryptoSession, error) {
	salt := append([]byte{}, nonceMac...)
	salt = append(salt, nonceIOS...)
	key := make([]byte, 32)
	if _, err := io.ReadFull(hkdf.New(sha256.New, shared, salt, nil), key); err != nil {
		return nil, err
	}
	// The Mac sends with the "nonce-mac" prefix and receives iOS frames encrypted
	// under "nonce-ios" — the inverse of the iOS endpoint.
	sendPrefix, err := deriveNoncePrefix(shared, "nonce-mac")
	if err != nil {
		return nil, err
	}
	recvPrefix, err := deriveNoncePrefix(shared, "nonce-ios")
	if err != nil {
		return nil, err
	}
	aead, err := chacha20poly1305.New(key)
	if err != nil {
		return nil, err
	}
	return &cryptoSession{
		aead:            aead,
		sendNoncePrefix: sendPrefix,
		recvNoncePrefix: recvPrefix,
	}, nil
}

func deriveNoncePrefix(shared []byte, label string) ([4]byte, error) {
	prefix := make([]byte, 4)
	if _, err := io.ReadFull(hkdf.New(sha256.New, shared, nil, []byte(label)), prefix); err != nil {
		return [4]byte{}, err
	}
	var out [4]byte
	copy(out[:], prefix)
	return out, nil
}

func (a *Agent) decryptPayload(frame *protocol.Frame) ([]byte, error) {
	// Hold sessionMu across the entire decrypt+update to eliminate TOCTOU
	// race on maxReceivedSeq and prevent crypto from being nullified mid-decrypt.
	a.sessionMu.Lock()
	defer a.sessionMu.Unlock()

	if a.crypto == nil {
		return nil, errors.New("missing session")
	}
	if frame.Seq <= a.maxReceivedSeq {
		return nil, fmt.Errorf("replay detected: seq %d <= %d", frame.Seq, a.maxReceivedSeq)
	}
	nonce := makeNonce(a.crypto.recvNoncePrefix, frame.Seq)
	payloadLen, err := protocol.PayloadLength(len(frame.Payload), 0)
	if err != nil {
		return nil, err
	}
	header := frame.HeaderBytes(payloadLen)
	plaintext, err := a.crypto.aead.Open(nil, nonce, frame.Payload, header)
	if err != nil {
		return nil, err
	}
	a.maxReceivedSeq = frame.Seq
	return plaintext, nil
}

func (a *Agent) sendEncryptedToRelay(ctx context.Context, frame *protocol.Frame) {
	a.encryptedRelaySendMu.Lock()
	defer a.encryptedRelaySendMu.Unlock()

	// Hold sessionMu across the entire encrypt operation to prevent
	// resetSession from nullifying crypto between the nil check and Seal.
	a.sessionMu.Lock()
	crypto := a.crypto
	if crypto == nil {
		a.sessionMu.Unlock()
		return
	}
	encryptedFrame := a.encryptRelayFrame(frame, crypto)
	a.sessionMu.Unlock()
	if encryptedFrame != nil {
		a.sendToRelay(ctx, encryptedFrame)
	}
}

// encryptRelayFrame assigns a sequence owned by the agent before encrypting.
// IPC frames carry the app's independent sequence, which cannot be reused in
// the Mac-to-iOS nonce space.
func (a *Agent) encryptRelayFrame(frame *protocol.Frame, crypto *cryptoSession) *protocol.Frame {
	outbound := *frame
	outbound.Seq = a.nextSeq()
	return encryptRelayFrameWithSequence(&outbound, crypto)
}

// encryptRelayFrameWithSequence returns an encrypted copy so callers can
// continue using the original plaintext payload for local state and push
// processing.
func encryptRelayFrameWithSequence(frame *protocol.Frame, crypto *cryptoSession) *protocol.Frame {
	encrypted := *frame
	encrypted.Flags |= protocol.FlagEncrypted
	payloadLen, err := protocol.PayloadLength(len(frame.Payload), crypto.aead.Overhead())
	if err != nil {
		return nil
	}
	header := encrypted.HeaderBytes(payloadLen)
	nonce := makeNonce(crypto.sendNoncePrefix, frame.Seq)
	encrypted.Payload = crypto.aead.Seal(nil, nonce, frame.Payload, header)
	return &encrypted
}

func makeNonce(prefix [4]byte, seq uint64) []byte {
	nonce := make([]byte, 12)
	copy(nonce[:4], prefix[:])
	binary.LittleEndian.PutUint64(nonce[4:], seq)
	return nonce
}

func (a *Agent) sendPairReject(ctx context.Context, reason string) {
	payload, err := json.Marshal(PairRejectPayload{Reason: reason})
	if err != nil {
		log.Printf("pair reject: marshal: %v", err)
		return
	}
	a.sendToRelay(ctx, &protocol.Frame{
		Version: 1,
		Type:    protocol.TypePairReject,
		Seq:     a.nextSeq(),
		Payload: payload,
	})
}

func (a *Agent) sendSessionStatus(status string) {
	a.sessionMu.Lock()
	pairedDeviceID := a.currentPeerID
	pairedDeviceName := a.currentPeerName
	a.sessionMu.Unlock()
	payload, err := json.Marshal(SessionStatusPayload{
		Status:           status,
		PairedDeviceID:   pairedDeviceID,
		PairedDeviceName: pairedDeviceName,
	})
	if err != nil {
		log.Printf("session status: marshal: %v", err)
		return
	}
	a.sendToIPC(&protocol.Frame{
		Version: 1,
		Type:    protocol.TypeSessionStatus,
		Seq:     a.nextSeq(),
		Payload: payload,
	})
}

func (a *Agent) updateRelayStatus(status string, retryIn time.Duration) {
	a.wsMu.Lock()
	a.relayStatus = status
	a.relayRetryInMS = retryIn.Milliseconds()
	a.wsMu.Unlock()
	a.sendRelayStatus()
}

func (a *Agent) sendRelayStatus() {
	a.wsMu.Lock()
	status := a.relayStatus
	retryInMS := a.relayRetryInMS
	if status == "" {
		if a.wsConn != nil {
			status = "connected"
		} else {
			status = "disconnected"
		}
	}
	a.wsMu.Unlock()

	payload, err := json.Marshal(RelayStatusPayload{
		Status:    status,
		RetryInMS: retryInMS,
	})
	if err != nil {
		log.Printf("relay status: marshal: %v", err)
		return
	}
	a.sendToIPC(&protocol.Frame{
		Version: 1,
		Type:    protocol.TypeRelayStatus,
		Seq:     a.nextSeq(),
		Payload: payload,
	})
}

func (a *Agent) sendCredentialError(err error) {
	payload, marshalErr := json.Marshal(map[string]string{"code": "relay_credentials_unavailable", "message": err.Error()})
	if marshalErr != nil {
		return
	}
	a.sendToIPC(&protocol.Frame{Version: 1, Type: protocol.TypeError, Seq: a.nextSeq(), Payload: payload})
}

// buildPairingInfo is what the pairing QR code is made from.
func (a *Agent) buildPairingInfo() (PairingInfoPayload, error) {
	credentials, err := a.currentRelayCredentials()
	if err != nil {
		return PairingInfoPayload{}, err
	}
	a.pairingMu.Lock()
	code := a.pairingCode
	expires := a.pairingExpires
	key := a.pairingKey
	a.pairingMu.Unlock()

	info := PairingInfoPayload{
		RelayURL:    a.relayBaseURL,
		DeviceID:    a.state.DeviceID,
		MacPub:      a.state.MacPublicKey,
		PairingCode: code,
		PairingKey:  base64.StdEncoding.EncodeToString(key),
		ExpiresAt:   expires.UTC().Format(time.RFC3339),
		RelaySecret: credentials.IOSSecret,
		RelayKeyID:  credentials.KeyID,
	}
	if a.phoneCredentialsSupported.Load() {
		pairID := pairWindowRelayID(expires.Unix())
		if secret, err := derivePhoneRelaySecret(credentials.MacSecret, pairID); err == nil {
			info.RelayPairID, info.RelayPairSecret = pairID, secret
		}
	}
	return info, nil
}

func (a *Agent) sendPairingInfo() {
	info, err := a.buildPairingInfo()
	if err != nil {
		a.sendCredentialError(err)
		return
	}
	data, err := json.Marshal(info)
	if err != nil {
		log.Printf("pairing info: marshal: %v", err)
		return
	}
	a.sendToIPC(&protocol.Frame{
		Version: 1,
		Type:    protocol.TypePairingInfo,
		Seq:     a.nextSeq(),
		Payload: data,
	})
}

// locationSummary mirrors the compact location used by iOS and newer Macs.
func locationSummary(tabTitle, projectName, branchName, currentDirectory string) string {
	tab := strings.TrimSpace(tabTitle)
	project := strings.TrimSpace(projectName)
	branch := strings.TrimSpace(branchName)
	if project != "" {
		for _, part := range []string{tab, branch} {
			if part != "" && !strings.EqualFold(part, project) {
				return project + " · " + part
			}
		}
		return project
	}
	if tab != "" {
		return tab
	}
	if branch != "" {
		return branch
	}
	directory := strings.TrimRight(strings.TrimSpace(currentDirectory), "/")
	return directory[strings.LastIndexByte(directory, '/')+1:]
}

// pushApprovalTitle leads with the tool name so the lock-screen banner reads
// "Codex needs approval" rather than a generic label.
func pushApprovalTitle(approval ApprovalNotificationPayload) string {
	if strings.TrimSpace(approval.FlaggedCommand) != "" && approval.FlaggedCommand != approval.Command {
		return "Protected action needs approval"
	}
	if tool := strings.TrimSpace(approval.ToolName); tool != "" {
		return tool + " needs approval"
	}
	return "Command approval"
}

func (a *Agent) relayAPIBaseURL() string {
	base := strings.TrimSuffix(a.relayBaseURL, "/")
	base = strings.TrimSuffix(base, "/connect")
	parsed, err := url.Parse(base)
	if err != nil {
		return base
	}
	switch parsed.Scheme {
	case "wss":
		parsed.Scheme = "https"
	case "ws":
		parsed.Scheme = "http"
	}
	return strings.TrimSuffix(parsed.String(), "/")
}

func (a *Agent) relayHTTPPost(ctx context.Context, path, scope string, payload any) error {
	body, err := json.Marshal(payload)
	if err != nil {
		return err
	}
	url := a.relayAPIBaseURL() + path
	req, err := http.NewRequest(http.MethodPost, url, bytes.NewReader(body))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	authorization, err := a.relayAuthorization(scope)
	if err != nil {
		return err
	}
	req.Header.Set("Authorization", authorization)
	ctx, cancel := context.WithTimeout(ctx, relayRequestTimeout)
	defer cancel()
	req = req.WithContext(ctx)
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return err
	}
	defer func() { _ = resp.Body.Close() }()
	if resp.StatusCode >= 300 {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 1024))
		return fmt.Errorf("relay http %s: %s %s", path, resp.Status, strings.TrimSpace(string(body)))
	}
	return nil
}

func (a *Agent) syncPendingState(ctx context.Context) {
	a.pendingStateMu.Lock()
	approvals := make([]ApprovalNotificationPayload, 0, len(a.pendingApprovals))
	for _, approval := range a.pendingApprovals {
		approvals = append(approvals, approval)
	}
	prompts := make([]RemoteInteractivePrompt, 0, len(a.pendingPrompts))
	for _, prompt := range a.pendingPrompts {
		prompts = append(prompts, prompt)
	}
	a.pendingStateMu.Unlock()

	a.pendingStateMu.Lock()
	if a.sessionEpoch == "" {
		a.sessionEpoch = newSessionEpoch()
	}
	// state_version inherits the Mac's spine seq when it is ahead (durable,
	// restart-monotonic), and falls back to a local increment otherwise —
	// e.g. iOS-triggered clears and Macs that predate spine_seq. max()
	// keeps the sequence strictly increasing within the epoch either way.
	next := a.stateVersion + 1
	if a.macSpineSeq > next {
		next = a.macSpineSeq
	}
	a.stateVersion = next
	epoch := a.sessionEpoch
	version := a.stateVersion
	a.pendingStateMu.Unlock()

	payload := PendingStatePayload{
		Approvals:          approvals,
		InteractivePrompts: prompts,
		SessionEpoch:       epoch,
		StateVersion:       version,
	}
	if err := a.relayHTTPPost(ctx, "/pending/"+a.state.DeviceID, "pending", payload); err != nil {
		log.Printf("pending state sync: %v", err)
	}
}

func (a *Agent) updatePendingApproval(ctx context.Context, payload []byte) {
	var approval ApprovalNotificationPayload
	if err := json.Unmarshal(payload, &approval); err != nil {
		log.Printf("pending approval sync: unmarshal: %v", err)
		return
	}
	if approval.RequestID == "" {
		return
	}

	a.pendingStateMu.Lock()
	a.pendingApprovals[approval.RequestID] = approval
	if approval.SpineSeq != nil && *approval.SpineSeq > a.macSpineSeq {
		a.macSpineSeq = *approval.SpineSeq
	}
	a.pendingStateMu.Unlock()
	a.syncPendingState(ctx)
}

func (a *Agent) clearPendingApproval(ctx context.Context, requestID string) {
	if requestID == "" {
		return
	}
	a.pendingStateMu.Lock()
	delete(a.pendingApprovals, requestID)
	a.pendingStateMu.Unlock()
	a.syncPendingState(ctx)
}

func (a *Agent) replacePendingPrompts(ctx context.Context, payload []byte) {
	var promptList InteractivePromptListPayload
	if err := json.Unmarshal(payload, &promptList); err != nil {
		log.Printf("pending prompt sync: unmarshal: %v", err)
		return
	}

	next := make(map[string]RemoteInteractivePrompt, len(promptList.Prompts))
	for _, prompt := range promptList.Prompts {
		if prompt.ID == "" {
			continue
		}
		next[prompt.ID] = prompt
	}

	a.pendingStateMu.Lock()
	a.pendingPrompts = next
	if promptList.SpineSeq != nil && *promptList.SpineSeq > a.macSpineSeq {
		a.macSpineSeq = *promptList.SpineSeq
	}
	a.pendingStateMu.Unlock()
	a.syncPendingState(ctx)
}

func (a *Agent) registerPushToken(ctx context.Context, pairedDeviceID, deviceName string, statePayload RemoteClientStatePayload) {
	payload := PushRegistrationPayload{
		PairedDeviceID:          pairedDeviceID,
		DeviceName:              deviceName,
		PushToken:               statePayload.PushToken,
		PushTopic:               statePayload.PushTopic,
		PushEnvironment:         statePayload.PushEnvironment,
		NotificationsAuthorized: statePayload.NotificationsAuthorized,
	}
	if err := a.relayHTTPPost(ctx, "/push/register/"+a.state.DeviceID, "push", payload); err != nil {
		log.Printf("push register: %v", err)
	}
}

// notifyPush POSTs the alert to the relay and reports whether it was
// accepted. Callers must record dedup state only on success — the relay now
// fails loudly (502) when nothing was delivered (e.g. APNs unconfigured), and
// a failed push must stay eligible for the next flush.
func (a *Agent) notifyPush(ctx context.Context, payload PushNotifyPayload) bool {
	if err := a.relayHTTPPost(ctx, "/push/notify/"+a.state.DeviceID, "push", payload); err != nil {
		log.Printf("push notify (%s): %v", payload.Kind, err)
		return false
	}
	return true
}

func (a *Agent) handleApprovalRequestForPush(ctx context.Context, payload []byte) {
	var approval ApprovalNotificationPayload
	if err := json.Unmarshal(payload, &approval); err != nil {
		log.Printf("approval push: unmarshal: %v", err)
		return
	}
	a.emitApprovalPush(ctx, approval)
}

// markPushedOnce reserves id and reports whether this was the first claim.
// This locked check-and-set is the single source of push dedup, shared by the
// approval, prompt, and notification-event emitters. If the subsequent relay
// POST fails, the caller must release the reservation with unmarkPushed so
// the alert stays eligible for the next flush — before this, one dropped
// attempt (relay/APNs misconfigured or unreachable) silenced the id forever.
func (a *Agent) markPushedOnce(seen map[string]time.Time, id string) bool {
	a.clientStateMu.Lock()
	defer a.clientStateMu.Unlock()
	if _, ok := seen[id]; ok {
		return false
	}
	seen[id] = time.Now()
	return true
}

func (a *Agent) unmarkPushed(seen map[string]time.Time, id string) {
	a.clientStateMu.Lock()
	defer a.clientStateMu.Unlock()
	delete(seen, id)
}

// emitApprovalPush sends a single approval push if the client is push-eligible
// and it hasn't already been pushed. Safe to call from the live frame handler
// or from a bulk flush (see flushPendingPushNotifications).
func (a *Agent) emitApprovalPush(ctx context.Context, approval ApprovalNotificationPayload) {
	if approval.RequestID == "" || !a.shouldNotifyClientViaPush() {
		return
	}
	if !a.markPushedOnce(a.notifiedApprovalIDs, approval.RequestID) {
		return
	}
	headline := approval.FlaggedCommand
	if strings.TrimSpace(headline) == "" {
		headline = approval.Command
	}
	// Prefer the Mac-composed push text (single formatter across surfaces);
	// the local formatters remain only as a fallback for older Macs.
	title := strings.TrimSpace(approval.PushTitle)
	if title == "" {
		title = pushApprovalTitle(approval)
	}
	subtitle := strings.TrimSpace(approval.PushSubtitle)
	if subtitle == "" {
		subtitle = locationSummary(approval.TabTitle, approval.ProjectName, approval.BranchName, "")
	}
	body := strings.TrimSpace(approval.PushBody)
	if body == "" {
		body = strings.TrimSpace(headline)
	}
	if body == "" {
		body = "Open Chau7 to review."
	}
	if !a.notifyPush(ctx, PushNotifyPayload{
		Kind:          "approval",
		Title:         title,
		Subtitle:      subtitle,
		Body:          body,
		RequestID:     approval.RequestID,
		ThreadID:      strings.TrimSpace(approval.TabTitle),
		OpenApprovals: true,
	}) {
		a.unmarkPushed(a.notifiedApprovalIDs, approval.RequestID)
	}
}

func (a *Agent) handleInteractivePromptListForPush(ctx context.Context, payload []byte) {
	var promptList InteractivePromptListPayload
	if err := json.Unmarshal(payload, &promptList); err != nil {
		log.Printf("interactive prompt push: unmarshal: %v", err)
		return
	}
	current := map[string]struct{}{}
	for _, prompt := range promptList.Prompts {
		if prompt.ID == "" {
			continue
		}
		current[prompt.ID] = struct{}{}
		a.emitInteractivePromptPush(ctx, prompt)
	}

	// Forget prompts the Mac no longer lists so they can push again if they
	// legitimately recur later.
	a.clientStateMu.Lock()
	for promptID := range a.notifiedPromptIDs {
		if _, ok := current[promptID]; !ok {
			delete(a.notifiedPromptIDs, promptID)
		}
	}
	a.clientStateMu.Unlock()
}

// emitInteractivePromptPush sends a single prompt push if the client is
// push-eligible and it hasn't already been pushed. Safe to call from the live
// frame handler or from a bulk flush (see flushPendingPushNotifications).
func (a *Agent) emitInteractivePromptPush(ctx context.Context, prompt RemoteInteractivePrompt) {
	if prompt.ID == "" || !a.shouldNotifyClientViaPush() {
		return
	}
	if !a.markPushedOnce(a.notifiedPromptIDs, prompt.ID) {
		return
	}
	title := strings.TrimSpace(prompt.PushTitle)
	if title == "" {
		title = "Input needed"
		if tool := strings.TrimSpace(prompt.ToolName); tool != "" {
			title = tool + " needs input"
		}
	}
	subtitle := strings.TrimSpace(prompt.PushSubtitle)
	if subtitle == "" {
		subtitle = locationSummary(prompt.TabTitle, prompt.ProjectName, prompt.BranchName, prompt.CurrentDirectory)
	}
	body := strings.TrimSpace(prompt.Prompt)
	if body == "" {
		body = "Open Chau7 to reply."
	}
	if !a.notifyPush(ctx, PushNotifyPayload{
		Kind:          "interactive_prompt",
		Title:         title,
		Subtitle:      subtitle,
		Body:          body,
		PromptID:      prompt.ID,
		ThreadID:      strings.TrimSpace(prompt.TabTitle),
		OpenApprovals: true,
	}) {
		a.unmarkPushed(a.notifiedPromptIDs, prompt.ID)
	}
}

// flushPendingPushNotifications pushes any currently-pending approvals and
// prompts that haven't been pushed yet. A prompt that was already pending when
// the phone locked never produces a new list frame, so without this the
// lock-screen alert never fires — this is the "no notifications while locked"
// gap. Dedup via the notified* maps keeps it from re-alerting.
// handleNotificationEventForPush relays a Mac-composed notification event
// (frame 0x52) as a push. The Mac decides *whether* and formats the text;
// the agent applies only its deliverability gate and at-most-once dedup per
// identity key.
func (a *Agent) handleNotificationEventForPush(ctx context.Context, payload []byte) {
	var event NotificationEventPayload
	if err := json.Unmarshal(payload, &event); err != nil {
		log.Printf("notification event push: unmarshal: %v", err)
		return
	}
	if event.IdentityKey == "" || event.Title == "" || !a.shouldNotifyClientViaPush() {
		return
	}
	if !a.markPushedOnce(a.notifiedEventKeys, event.IdentityKey) {
		return
	}
	if !a.notifyPush(ctx, PushNotifyPayload{
		Kind:          event.Kind,
		Title:         event.Title,
		Subtitle:      event.Subtitle,
		Body:          event.Body,
		ThreadID:      event.ThreadID,
		IdentityKey:   event.IdentityKey,
		OpenApprovals: false,
	}) {
		a.unmarkPushed(a.notifiedEventKeys, event.IdentityKey)
	}
}

func (a *Agent) flushPendingPushNotifications(ctx context.Context) {
	if !a.shouldNotifyClientViaPush() {
		return
	}
	a.pendingStateMu.Lock()
	prompts := make([]RemoteInteractivePrompt, 0, len(a.pendingPrompts))
	for _, prompt := range a.pendingPrompts {
		prompts = append(prompts, prompt)
	}
	approvals := make([]ApprovalNotificationPayload, 0, len(a.pendingApprovals))
	for _, approval := range a.pendingApprovals {
		approvals = append(approvals, approval)
	}
	a.pendingStateMu.Unlock()

	for _, approval := range approvals {
		a.emitApprovalPush(ctx, approval)
	}
	for _, prompt := range prompts {
		a.emitInteractivePromptPush(ctx, prompt)
	}
}

func (a *Agent) sendToRelay(ctx context.Context, frame *protocol.Frame) {
	a.wsMu.Lock()
	conn := a.wsConn
	a.wsMu.Unlock()
	if conn == nil {
		return
	}
	data := frame.Encode()
	if data == nil {
		log.Printf("relay write: invalid frame length")
		return
	}
	if len(data) > maxRelayFrameSize {
		// Sending it would make the relay close this connection.
		log.Printf("relay write: dropped 0x%02x frame of %d bytes, above the relay limit", frame.Type, len(data))
		return
	}
	ctx, cancel := context.WithTimeout(ctx, 5*time.Second)
	defer cancel()
	if err := conn.Write(ctx, websocket.MessageBinary, data); err != nil {
		log.Printf("relay write: %v", err)
	}
}

func (a *Agent) sendToIPC(frame *protocol.Frame) {
	a.ipcMu.Lock()
	conn := a.ipcConn
	a.ipcMu.Unlock()
	if conn == nil {
		return
	}
	if err := writeIPCFrame(conn, frame); err != nil {
		log.Printf("ipc write: %v", err)
	}
}

func (a *Agent) relayConnectURL() string {
	base := strings.TrimSuffix(a.relayBaseURL, "/")
	return fmt.Sprintf("%s/%s?role=mac", base, a.state.DeviceID)
}

// relayDialOptions carries the connect-scoped auth token in the Authorization
// header of the WebSocket upgrade request (never in the query string). Returns
// nil when no relay secret is configured (unauthenticated rollout mode).
func (a *Agent) relayDialOptions() (*websocket.DialOptions, error) {
	token, err := a.relayAuthorization("connect")
	if err != nil {
		return nil, err
	}
	header := http.Header{}
	header.Set("Authorization", token)
	return &websocket.DialOptions{HTTPHeader: header}, nil
}

func (a *Agent) refreshPairingCode() {
	code := newPairingCode()
	key := make([]byte, 32)
	if _, err := rand.Read(key); err != nil {
		log.Fatalf("crypto/rand failed: %v", err)
	}
	expires := time.Now().Add(pairingTTL)
	a.pairingMu.Lock()
	a.pairingCode = code
	a.pairingKey = key
	a.pairingExpires = expires
	a.pairingMu.Unlock()
}

func newPairingCode() string {
	b := make([]byte, 4)
	if _, err := rand.Read(b); err != nil {
		log.Fatalf("crypto/rand failed: %v", err)
	}
	code := binary.LittleEndian.Uint32(b) % 1000000
	return fmt.Sprintf("%06d", code)
}

func (a *Agent) nextSeq() uint64 {
	return atomic.AddUint64(&a.sendSeq, 1) - 1
}

// generateRelayToken mints a scoped, single-use relay auth token (v2).
//
// Wire format:   v2.{ts}.{nonce}.{scope}.{base64url_sig}
// Signed message: v2:{deviceID}:{role}:{scope}:{ts}:{nonce}
//
// The signed message binds the token to one device, role, and scope; the nonce
// (enforced single-use by the relay) defeats capture-and-replay. Tokens travel
// only in the Authorization header, never the URL query string.
func generateRelayToken(deviceID, role, scope, keyID, secret string) string {
	ts := fmt.Sprintf("%d", time.Now().Unix())
	nonceBytes := make([]byte, 16)
	if _, err := rand.Read(nonceBytes); err != nil {
		log.Fatalf("crypto/rand failed: %v", err)
	}
	nonce := base64.RawURLEncoding.EncodeToString(nonceBytes)
	return signRelayToken(deviceID, role, scope, keyID, secret, ts, nonce)
}

func signRelayToken(deviceID, role, scope, keyID, secret, ts, nonce string) string {
	msg := "v3:" + keyID + ":" + deviceID + ":" + role + ":" + scope + ":" + ts + ":" + nonce
	mac := hmac.New(sha256.New, []byte(secret))
	mac.Write([]byte(msg))
	sig := base64.RawURLEncoding.EncodeToString(mac.Sum(nil))
	return "v3." + keyID + "." + ts + "." + nonce + "." + scope + "." + sig
}

func fingerprint(pubKey string) string {
	data, err := base64.StdEncoding.DecodeString(pubKey)
	if err != nil {
		log.Printf("fingerprint: base64 decode: %v", err)
		return ""
	}
	return fingerprintBytes(data)
}

func readIPCFrame(reader *bufio.Reader) (*protocol.Frame, error) {
	var lenBuf [4]byte
	if _, err := io.ReadFull(reader, lenBuf[:]); err != nil {
		return nil, err
	}
	length := binary.LittleEndian.Uint32(lenBuf[:])
	if length == 0 || length > maxFrameSize {
		return nil, errors.New("invalid ipc frame length")
	}
	buf := make([]byte, length)
	if _, err := io.ReadFull(reader, buf); err != nil {
		return nil, err
	}
	return protocol.DecodeFrame(buf)
}

func writeIPCFrame(conn *net.UnixConn, frame *protocol.Frame) error {
	payload := frame.Encode()
	if payload == nil {
		return protocol.ErrInvalidLength
	}
	if len(payload) > maxFrameSize {
		return errors.New("frame too large")
	}
	// Single atomic write: length prefix + payload in one buffer to prevent
	// interleaving if another goroutine writes concurrently.
	buf := make([]byte, 4+len(payload))
	wireLength, err := protocol.PayloadLength(len(payload), 0)
	if err != nil {
		return err
	}
	binary.LittleEndian.PutUint32(buf[:4], wireLength)
	copy(buf[4:], payload)
	_, err = conn.Write(buf)
	return err
}

func defaultSocketPath() string {
	home, err := os.UserHomeDir()
	if err != nil {
		log.Printf("user home dir: %v, falling back to /tmp", err)
		return "/tmp/chau7-remote.sock"
	}
	return filepath.Join(home, "Library/Application Support/Chau7/remote.sock")
}

func defaultStatePath() string {
	home, err := os.UserHomeDir()
	if err != nil {
		log.Printf("user home dir: %v, falling back to /tmp", err)
		return "/tmp/chau7-remote-state.json"
	}
	return filepath.Join(home, ".chau7/remote/state.json")
}
