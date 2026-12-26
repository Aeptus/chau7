package agent

import (
	"bufio"
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/chau7/chau7-remote/internal/protocol"
	"github.com/coder/websocket"
	"golang.org/x/crypto/curve25519"
)

func TestAnnounceIPCConnectionReplaysExistingSessionStatus(t *testing.T) {
	for _, tt := range []struct {
		name         string
		sessionReady bool
		wantStatus   string
	}{
		{name: "ready session", sessionReady: true, wantStatus: "ready"},
		{name: "disconnected session", sessionReady: false, wantStatus: "disconnected"},
	} {
		t.Run(tt.name, func(t *testing.T) {
			socketPath := fmt.Sprintf("/tmp/ch7-ipc-%d.sock", time.Now().UnixNano())
			t.Cleanup(func() { _ = os.Remove(socketPath) })
			listener, err := net.ListenUnix("unix", &net.UnixAddr{
				Name: socketPath,
				Net:  "unix",
			})
			if err != nil {
				t.Fatalf("listen unix: %v", err)
			}
			t.Cleanup(func() { _ = listener.Close() })

			accepted := make(chan *net.UnixConn, 1)
			acceptErr := make(chan error, 1)
			go func() {
				conn, err := listener.AcceptUnix()
				if err != nil {
					acceptErr <- err
					return
				}
				accepted <- conn
			}()

			client, err := net.DialUnix("unix", nil, listener.Addr().(*net.UnixAddr))
			if err != nil {
				t.Fatalf("dial unix: %v", err)
			}
			t.Cleanup(func() { _ = client.Close() })

			var server *net.UnixConn
			select {
			case server = <-accepted:
			case err := <-acceptErr:
				t.Fatalf("accept unix: %v", err)
			case <-time.After(time.Second):
				t.Fatal("timed out accepting unix connection")
			}
			t.Cleanup(func() { _ = server.Close() })

			a := &Agent{
				state:        &State{DeviceID: "mac-device"},
				credentials:  testRelayCredentials(t, "mac-device"),
				ipcConn:      client,
				sessionReady: tt.sessionReady,
			}
			a.announceIPCConnection()

			reader := bufio.NewReader(server)
			pairingFrame, err := readIPCFrame(reader)
			if err != nil {
				t.Fatalf("read pairing frame: %v", err)
			}
			if pairingFrame.Type != protocol.TypePairingInfo {
				t.Fatalf("first frame type = 0x%02x, want pairing info", pairingFrame.Type)
			}

			relayFrame, err := readIPCFrame(reader)
			if err != nil {
				t.Fatalf("read relay status frame: %v", err)
			}
			if relayFrame.Type != protocol.TypeRelayStatus {
				t.Fatalf("second frame type = 0x%02x, want relay status", relayFrame.Type)
			}
			var relayStatus RelayStatusPayload
			if err := json.Unmarshal(relayFrame.Payload, &relayStatus); err != nil {
				t.Fatalf("decode relay status: %v", err)
			}
			if relayStatus.Status != "disconnected" {
				t.Fatalf("relay status = %q, want disconnected", relayStatus.Status)
			}

			statusFrame, err := readIPCFrame(reader)
			if err != nil {
				t.Fatalf("read session status frame: %v", err)
			}
			if statusFrame.Type != protocol.TypeSessionStatus {
				t.Fatalf("third frame type = 0x%02x, want session status", statusFrame.Type)
			}
			var status SessionStatusPayload
			if err := json.Unmarshal(statusFrame.Payload, &status); err != nil {
				t.Fatalf("decode session status: %v", err)
			}
			if status.Status != tt.wantStatus {
				t.Fatalf("session status = %q, want %q", status.Status, tt.wantStatus)
			}
		})
	}
}

// testPairingKey is the QR secret the pairing tests share.
var testPairingKey = bytes.Repeat([]byte{0x2a}, 32)

// proofFor returns the proof a phone that scanned a's QR would send.
func proofFor(a *Agent, iosPub string) string {
	a.pairingKey = testPairingKey
	return pairingProof(testPairingKey, a.state.DeviceID, iosPub, a.pairingCode)
}

func TestPairRequestWithValidProofIsAuthorized(t *testing.T) {
	a := &Agent{
		state:          &State{DeviceID: "mac-device"},
		pairingCode:    "123456",
		pairingExpires: time.Date(2026, 3, 13, 12, 0, 0, 0, time.UTC),
	}
	before := time.Date(2026, 3, 13, 11, 59, 0, 0, time.UTC)

	request := PairRequestPayload{PairingProof: proofFor(a, "new-ios-pub"), IOSPub: "new-ios-pub"}
	if reason := a.pairRequestRejection(request, before); reason != "" {
		t.Fatalf("expected a valid proof to authorize the request, got %q", reason)
	}
	after := time.Date(2026, 3, 13, 12, 1, 0, 0, time.UTC)
	if reason := a.pairRequestRejection(request, after); reason != "expired_code" {
		t.Fatalf("expected an expired pairing to be rejected, got %q", reason)
	}
}

// The shared fixtures are the cross-language vector: the phone must compute
// the same proof from the same QR.
func TestPairingProofMatchesTheSharedFixtures(t *testing.T) {
	var info PairingInfoPayload
	var request PairRequestPayload
	infoJSON, err := os.ReadFile("../../docs/fixtures/pairing_info.json")
	if err != nil {
		t.Fatal(err)
	}
	requestJSON, err := os.ReadFile("../../docs/fixtures/pair_request.json")
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(infoJSON, &info); err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(requestJSON, &request); err != nil {
		t.Fatal(err)
	}
	key, err := base64.StdEncoding.DecodeString(info.PairingKey)
	if err != nil || len(key) != 32 {
		t.Fatalf("fixture pairing key must be 32 base64 bytes: %v", err)
	}
	if got := pairingProof(key, info.DeviceID, request.IOSPub, info.PairingCode); got != request.PairingProof {
		t.Fatalf("proof drifted from the fixture: got %q", got)
	}
}

// The attack the proof exists for: whoever forwards the request swaps in a key
// of its own. The proof covers the key, so the swap invalidates it.
func TestPairingProofDoesNotTransferToAnotherKey(t *testing.T) {
	a := &Agent{
		state:          &State{DeviceID: "mac-device"},
		pairingCode:    "123456",
		pairingExpires: time.Now().Add(time.Minute),
	}
	proof := proofFor(a, "real-ios-pub")

	if reason := a.pairRequestRejection(PairRequestPayload{PairingProof: proof, IOSPub: "attacker-pub"}, time.Now()); reason != "invalid_code" {
		t.Fatalf("expected a proof replayed with another key to be rejected, got %q", reason)
	}
}

// The six-digit code used to cross the relay in cleartext and authorise the
// request by itself. It no longer authorises anything.
func TestPairingCodeAloneIsRejected(t *testing.T) {
	a := &Agent{
		state:          &State{DeviceID: "mac-device"},
		pairingCode:    "123456",
		pairingKey:     testPairingKey,
		pairingExpires: time.Now().Add(time.Minute),
	}

	if reason := a.pairRequestRejection(PairRequestPayload{PairingCode: "123456", IOSPub: "old-phone-pub"}, time.Now()); reason != "update_required" {
		t.Fatalf("expected a code-only request to ask for an app update, got %q", reason)
	}
}

func TestIsPairRequestAuthorizedAcceptsKnownIOSKeyAfterExpiry(t *testing.T) {
	a := &Agent{
		state:          &State{PairedDevices: []PairedDevice{{ID: "known", IOSPublicKey: "known-ios-pub", PublicKeyFingerprint: "known"}}},
		pairingCode:    "123456",
		pairingExpires: time.Date(2026, 3, 13, 12, 0, 0, 0, time.UTC),
	}

	if a.pairRequestRejection(PairRequestPayload{
		PairingCode: "000000",
		IOSPub:      "known-ios-pub",
	}, time.Date(2026, 3, 13, 13, 0, 0, 0, time.UTC)) != "" {
		t.Fatal("expected known iOS key to authorize reconnect after pairing code expiry")
	}
}

func TestIsPairRequestAuthorizedRejectsUnknownIOSKeyAfterExpiry(t *testing.T) {
	a := &Agent{
		state:          &State{PairedDevices: []PairedDevice{{ID: "known", IOSPublicKey: "known-ios-pub", PublicKeyFingerprint: "known"}}},
		pairingCode:    "123456",
		pairingExpires: time.Date(2026, 3, 13, 12, 0, 0, 0, time.UTC),
	}

	if a.pairRequestRejection(PairRequestPayload{
		PairingCode: "000000",
		IOSPub:      "other-ios-pub",
	}, time.Date(2026, 3, 13, 13, 0, 0, 0, time.UTC)) == "" {
		t.Fatal("expected unknown iOS key to be rejected after pairing code expiry")
	}
}

func TestValidatedIOSPublicKeyRejectsMalformedBase64(t *testing.T) {
	if _, err := validatedIOSPublicKey("%%%"); err == nil {
		t.Fatal("expected malformed base64 iOS key to be rejected")
	}
}

func TestValidatedIOSPublicKeyRejectsLowOrderPoint(t *testing.T) {
	if _, err := validatedIOSPublicKey("AQAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="); err == nil {
		t.Fatal("expected low-order iOS key to be rejected")
	}
}

func TestHandlePairRequestChangesPeerAndWaitsForFreshIOSHello(t *testing.T) {
	iosPub := base64.StdEncoding.EncodeToString(bytes.Repeat([]byte{9}, 32))
	macPub := base64.StdEncoding.EncodeToString(bytes.Repeat([]byte{7}, 32))
	macNonce := []byte{1, 2, 3, 4}
	iosNonce := []byte{5, 6, 7, 8}

	a := &Agent{
		state: &State{
			DeviceID:     "mac-device",
			MacPublicKey: macPub,
		},
		pairingCode:     "123456",
		pairingExpires:  time.Now().Add(time.Minute),
		macName:         "Test Mac",
		statePath:       t.TempDir() + "/state.json",
		crypto:          &cryptoSession{},
		macNonce:        append([]byte(nil), macNonce...),
		iosNonce:        append([]byte(nil), iosNonce...),
		currentIOSPub:   "stale-ios-pub",
		currentPeerID:   "stale-peer",
		currentPeerName: "Old Phone",
		sessionReady:    true,
		maxReceivedSeq:  42,
	}

	payload, err := json.Marshal(PairRequestPayload{
		DeviceID:     "mac-device",
		PairingProof: proofFor(a, iosPub),
		IOSPub:       iosPub,
		IOSName:      "New Phone",
	})
	if err != nil {
		t.Fatalf("marshal pair request: %v", err)
	}

	a.handlePairRequest(context.Background(), payload)

	if a.crypto != nil {
		t.Fatal("expected stale session crypto to be cleared before repair handshake")
	}
	if len(a.iosNonce) != 0 {
		t.Fatal("changed pairing identity must wait for that peer's fresh iOS HELLO")
	}
	if a.sessionReady {
		t.Fatal("expected sessionReady to be cleared for repair handshake")
	}
	if a.maxReceivedSeq != 0 {
		t.Fatalf("expected maxReceivedSeq to reset, got %d", a.maxReceivedSeq)
	}
	if a.currentIOSPub != iosPub {
		t.Fatal("expected repaired session to track the newly paired iOS public key")
	}
	// The claimed identity is deliberately NOT promoted to trusted here. PAIR_
	// REQUEST is an unencrypted, relay-forwarded frame, so the key in it is
	// attacker-chosen; trust is granted only after the peer proves possession
	// with the encrypted handshake (confirmPendingPair).
	if a.currentPeerID != "" {
		t.Fatalf("expected unproven identity to stay untrusted, got peer id %q", a.currentPeerID)
	}
	if a.state.FindPairedDeviceByPublicKey(iosPub) != nil {
		t.Fatal("pair request must not persist an identity before the handshake proves possession")
	}
	if a.pendingPair == nil || a.pendingPair.iosPub != iosPub {
		t.Fatal("expected the claimed identity to be held provisionally")
	}
	if !bytes.Equal(a.macNonce, macNonce) {
		t.Fatal("pairing identity repair must re-send rather than rotate the Mac nonce")
	}
}

func TestPairRequestAloneNeverPersistsIdentity(t *testing.T) {
	// The attack: the relay relays PAIR_REQUEST verbatim and unencrypted, so it
	// learns the pairing code and can append a key pair of its own. Trust must
	// not move until the peer proves it holds the private key.
	a, iosPub := makePairTestAgent(t)
	a.pairingCode = "424242"
	a.pairingExpires = time.Now().Add(time.Minute)

	payload, err := json.Marshal(PairRequestPayload{
		DeviceID:     "mac-device",
		PairingProof: proofFor(a, iosPub),
		IOSPub:       iosPub,
		IOSName:      "Attacker",
	})
	if err != nil {
		t.Fatalf("marshal pair request: %v", err)
	}
	a.handlePairRequest(context.Background(), payload)

	if a.state.FindPairedDeviceByPublicKey(iosPub) != nil {
		t.Fatal("identity was persisted from an unproven pair request")
	}
}

func TestConfirmPendingPairPersistsOnlyTheProvenIdentity(t *testing.T) {
	a, iosPub := makePairTestAgent(t)
	a.pairingCode = "424242"
	a.pairingExpires = time.Now().Add(time.Minute)
	a.setPendingPair("Real Phone", iosPub)
	a.currentIOSPub = iosPub

	if !a.confirmPendingPairWithIdentity(fixtureUUID) {
		t.Fatal("proven pairing failed")
	}
	saved, err := loadState(a.statePath, fixtureUUID)
	if err != nil || saved == nil || saved.FindPairedDeviceByPublicKey(iosPub) == nil {
		t.Fatalf("paired device did not survive state reload: %v", err)
	}

	device := a.state.FindPairedDeviceByPublicKey(iosPub)
	if device == nil {
		t.Fatal("a proven identity must be persisted")
	}
	if device.Name != "Real Phone" {
		t.Fatalf("expected the proven name to be stored, got %q", device.Name)
	}
	if a.currentPeerID != device.ID {
		t.Fatal("expected the trusted peer to become current after proof")
	}
	if a.pairingCode == "424242" {
		t.Fatal("a pairing code that admitted a new phone must not stay valid")
	}
}

func TestConfirmPendingPairRefusesIdentityNotProvenByHandshake(t *testing.T) {
	// A second pair request arriving mid-handshake must not be able to have its
	// key promoted by the proof belonging to the first.
	a, claimedPub := makePairTestAgent(t)
	a.setPendingPair("Attacker", claimedPub)
	a.currentIOSPub = "some-other-proven-key"

	a.confirmPendingPair()

	if a.state.FindPairedDeviceByPublicKey(claimedPub) != nil {
		t.Fatal("an identity the handshake did not prove must not be persisted")
	}
}

func TestConfirmPendingPairIgnoresStaleClaims(t *testing.T) {
	a, iosPub := makePairTestAgent(t)
	a.setPendingPair("Late Phone", iosPub)
	a.currentIOSPub = iosPub
	a.pendingPair.claimedAt = time.Now().Add(-2 * pendingPairTTL)

	a.confirmPendingPair()

	if a.state.FindPairedDeviceByPublicKey(iosPub) != nil {
		t.Fatal("a claim older than the TTL must not be persisted")
	}
}

func TestHandleHelloRekeysStaleSessionForFreshIOSNonce(t *testing.T) {
	a, oldNonce, macNonce := makeHandshakeTestAgent(t)
	newNonce := bytes.Repeat([]byte{0xB2}, 16)
	payload, err := json.Marshal(HelloPayload{
		DeviceID: "mac-device",
		Role:     "ios",
		Nonce:    base64.StdEncoding.EncodeToString(newNonce),
		PubKeyFP: a.state.PairedDevices[0].PublicKeyFingerprint,
	})
	if err != nil {
		t.Fatalf("marshal hello: %v", err)
	}

	a.handleHello(context.Background(), payload)

	if bytes.Equal(oldNonce, a.iosNonce) || !bytes.Equal(a.iosNonce, newNonce) {
		t.Fatal("fresh iOS HELLO must replace the stale client nonce")
	}
	if !bytes.Equal(a.macNonce, macNonce) {
		t.Fatal("in-place rekey must preserve the Mac nonce")
	}
	if a.crypto == nil {
		t.Fatal("fresh iOS HELLO should establish the replacement crypto epoch")
	}
	if a.sessionReady {
		t.Fatal("local key derivation must await encrypted iOS SESSION_READY confirmation")
	}
	if a.maxReceivedSeq != 0 {
		t.Fatalf("replacement epoch must reset replay state, got %d", a.maxReceivedSeq)
	}
}

func TestHandleHelloIsIdempotentForSameIOSNonce(t *testing.T) {
	a, iosNonce, macNonce := makeHandshakeTestAgent(t)
	originalCrypto := a.crypto
	a.maxReceivedSeq = 42
	payload, err := json.Marshal(HelloPayload{
		DeviceID: "mac-device",
		Role:     "ios",
		Nonce:    base64.StdEncoding.EncodeToString(iosNonce),
		PubKeyFP: a.state.PairedDevices[0].PublicKeyFingerprint,
	})
	if err != nil {
		t.Fatalf("marshal hello: %v", err)
	}

	a.handleHello(context.Background(), payload)

	if a.crypto != originalCrypto {
		t.Fatal("duplicate HELLO must retain the active crypto instance")
	}
	if a.maxReceivedSeq != 42 {
		t.Fatalf("duplicate HELLO must retain replay state, got %d", a.maxReceivedSeq)
	}
	if !bytes.Equal(a.macNonce, macNonce) {
		t.Fatal("duplicate HELLO must re-send the same Mac nonce")
	}
}

func TestHandleHelloCannotDisplaceTrustedPeerWithUnknownIdentity(t *testing.T) {
	a, iosNonce, _ := makeHandshakeTestAgent(t)
	originalCrypto := a.crypto
	payload, err := json.Marshal(HelloPayload{
		DeviceID: "mac-device",
		Role:     "ios",
		Nonce:    base64.StdEncoding.EncodeToString(bytes.Repeat([]byte{0xCC}, 16)),
		PubKeyFP: "unrecognized-fingerprint",
	})
	if err != nil {
		t.Fatalf("marshal hello: %v", err)
	}

	a.handleHello(context.Background(), payload)

	if a.crypto != originalCrypto || !bytes.Equal(a.iosNonce, iosNonce) {
		t.Fatal("an unknown identity must not invalidate the trusted peer epoch")
	}
}

// A second phone (or a phone with a regenerated key) pairs while another
// identity is still current on this relay connection. Its HELLO is not yet
// persisted, but it is the identity the pairing code just admitted.
func TestNewPhoneCanPairWhileAnotherIdentityIsCurrent(t *testing.T) {
	a, _, _ := makeHandshakeTestAgent(t)
	a.pairingCode = "123456"
	a.pairingExpires = time.Now().Add(time.Minute)
	newPrivate := bytes.Repeat([]byte{0x53}, 32)
	newPublic, err := curve25519.X25519(newPrivate, curve25519.Basepoint)
	if err != nil {
		t.Fatalf("derive new iOS public key: %v", err)
	}
	newPub := base64.StdEncoding.EncodeToString(newPublic)
	newNonce := bytes.Repeat([]byte{0xD4}, 16)
	hello, err := json.Marshal(HelloPayload{
		DeviceID: "mac-device",
		Role:     "ios",
		Nonce:    base64.StdEncoding.EncodeToString(newNonce),
		PubKeyFP: fingerprintBytes(newPublic),
	})
	if err != nil {
		t.Fatalf("marshal hello: %v", err)
	}
	request, err := json.Marshal(PairRequestPayload{
		DeviceID:     "mac-device",
		PairingProof: proofFor(a, newPub),
		IOSPub:       newPub,
		IOSName:      "New Phone",
	})
	if err != nil {
		t.Fatalf("marshal pair request: %v", err)
	}

	// iOS sends HELLO then PAIR_REQUEST, and repeats both every second.
	a.handleHello(context.Background(), hello)
	a.handlePairRequest(context.Background(), request)
	a.handleHello(context.Background(), hello)

	if !bytes.Equal(a.iosNonce, newNonce) {
		t.Fatal("the HELLO of the identity being paired must be accepted")
	}
	if a.crypto == nil {
		t.Fatal("the new phone's handshake must reach a crypto session")
	}
}

func TestSessionReadyRequiresEncryptedIOSConfirmation(t *testing.T) {
	a, _, _ := makeHandshakeTestAgent(t)
	a.sessionReady = false
	payload, err := json.Marshal(SessionReadyPayload{SessionID: "ios-session"})
	if err != nil {
		t.Fatalf("marshal session ready: %v", err)
	}

	a.handleRelayFrame(context.Background(), &protocol.Frame{
		Version: 1,
		Type:    protocol.TypeSessionReady,
		Seq:     1,
		Payload: payload,
	})
	if a.sessionReady {
		t.Fatal("plaintext SESSION_READY must not confirm the crypto epoch")
	}

	iosCrypto := &cryptoSession{
		aead:            a.crypto.aead,
		sendNoncePrefix: a.crypto.recvNoncePrefix,
		recvNoncePrefix: a.crypto.sendNoncePrefix,
	}
	encrypted := encryptRelayFrameWithSequence(&protocol.Frame{
		Version: 1,
		Type:    protocol.TypeSessionReady,
		Seq:     2,
		Payload: payload,
	}, iosCrypto)
	a.handleRelayFrame(context.Background(), encrypted)
	if !a.sessionReady {
		t.Fatal("encrypted iOS SESSION_READY must confirm the crypto epoch")
	}
}

func makeHandshakeTestAgent(t *testing.T) (*Agent, []byte, []byte) {
	t.Helper()
	macPrivate := bytes.Repeat([]byte{0x31}, 32)
	macPublic, err := curve25519.X25519(macPrivate, curve25519.Basepoint)
	if err != nil {
		t.Fatalf("derive Mac public key: %v", err)
	}
	iosPrivate := bytes.Repeat([]byte{0x42}, 32)
	iosPublic, err := curve25519.X25519(iosPrivate, curve25519.Basepoint)
	if err != nil {
		t.Fatalf("derive iOS public key: %v", err)
	}
	shared, err := curve25519.X25519(macPrivate, iosPublic)
	if err != nil {
		t.Fatalf("derive shared key: %v", err)
	}
	macNonce := bytes.Repeat([]byte{0xA1}, 16)
	iosNonce := bytes.Repeat([]byte{0xB1}, 16)
	crypto, err := newCryptoSession(shared, macNonce, iosNonce)
	if err != nil {
		t.Fatalf("create crypto session: %v", err)
	}
	iosPublicEncoded := base64.StdEncoding.EncodeToString(iosPublic)
	device := PairedDevice{
		ID:                   "ios-device",
		Name:                 "Test iPhone",
		IOSPublicKey:         iosPublicEncoded,
		PublicKeyFingerprint: fingerprintBytes(iosPublic),
	}
	return &Agent{
		state: &State{
			DeviceID:      "mac-device",
			MacPrivateKey: base64.StdEncoding.EncodeToString(macPrivate),
			MacPublicKey:  base64.StdEncoding.EncodeToString(macPublic),
			PairedDevices: []PairedDevice{device},
		},
		statePath:       t.TempDir() + "/state.json",
		crypto:          crypto,
		macNonce:        append([]byte(nil), macNonce...),
		iosNonce:        append([]byte(nil), iosNonce...),
		currentIOSPub:   iosPublicEncoded,
		currentPeerID:   device.ID,
		currentPeerName: device.Name,
		sessionReady:    true,
	}, iosNonce, macNonce
}

// makePairTestAgent builds an agent with no trusted devices, for exercising the
// pairing path where trust must not be granted without a possession proof.
func makePairTestAgent(t *testing.T) (*Agent, string) {
	t.Helper()
	macPrivate := bytes.Repeat([]byte{0x51}, 32)
	macPublic, err := curve25519.X25519(macPrivate, curve25519.Basepoint)
	if err != nil {
		t.Fatalf("derive Mac public key: %v", err)
	}
	iosPrivate := bytes.Repeat([]byte{0x61}, 32)
	iosPublic, err := curve25519.X25519(iosPrivate, curve25519.Basepoint)
	if err != nil {
		t.Fatalf("derive iOS public key: %v", err)
	}
	return &Agent{
		state: &State{
			DeviceID:      "mac-device",
			MacPrivateKey: base64.StdEncoding.EncodeToString(macPrivate),
			MacPublicKey:  base64.StdEncoding.EncodeToString(macPublic),
		},
		statePath: t.TempDir() + "/state.json",
	}, base64.StdEncoding.EncodeToString(iosPublic)
}

func TestRelayAPIBaseURLConvertsWebsocketSchemesForHTTPPosts(t *testing.T) {
	tests := []struct {
		name     string
		relayURL string
		want     string
	}{
		{
			name:     "secure websocket",
			relayURL: "wss://relay.chau7.sh/connect",
			want:     "https://relay.chau7.sh",
		},
		{
			name:     "plaintext websocket",
			relayURL: "ws://relay.chau7.sh/connect",
			want:     "http://relay.chau7.sh",
		},
		{
			name:     "https passthrough",
			relayURL: "https://relay.chau7.sh/connect",
			want:     "https://relay.chau7.sh",
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			a := &Agent{relayBaseURL: tt.relayURL}
			if got := a.relayAPIBaseURL(); got != tt.want {
				t.Fatalf("relayAPIBaseURL() = %q, want %q", got, tt.want)
			}
		})
	}
}

func TestRequiresEncryptedRelayFrame(t *testing.T) {
	required := []uint8{
		protocol.TypeSessionReady,
		protocol.TypeClientState,
		protocol.TypeTabSwitch,
		protocol.TypeInput,
		protocol.TypeKeyInput,
		protocol.TypeInteractivePromptResponse,
		protocol.TypePaneInput,
		protocol.TypeTerminalViewport,
		protocol.TypeCheckpointRequest,
		protocol.TypeRemoteTelemetry,
		protocol.TypeApprovalResponse,
	}
	for _, frameType := range required {
		if !requiresEncryptedRelayFrame(frameType) {
			t.Fatalf("frame type 0x%02x should require encryption", frameType)
		}
	}

	allowedCleartext := []uint8{
		protocol.TypeHello,
		protocol.TypePairRequest,
		protocol.TypePairAccept,
		protocol.TypePairReject,
		protocol.TypePing,
	}
	for _, frameType := range allowedCleartext {
		if requiresEncryptedRelayFrame(frameType) {
			t.Fatalf("frame type 0x%02x should not require encryption", frameType)
		}
	}
}

func TestAgentEncryptRelayFrameUsesAgentOwnedSequence(t *testing.T) {
	crypto, err := newCryptoSession(
		bytes.Repeat([]byte{0x11}, 32),
		bytes.Repeat([]byte{0x22}, 16),
		bytes.Repeat([]byte{0x33}, 16),
	)
	if err != nil {
		t.Fatalf("new crypto session: %v", err)
	}

	a := &Agent{sendSeq: 9}
	frame := &protocol.Frame{
		Version: 1,
		Type:    protocol.TypeInteractivePromptList,
		Seq:     1, // the Mac app's independent IPC sequence
		Payload: []byte(`{"prompts":[{"id":"prompt-1"}]}`),
	}

	first := a.encryptRelayFrame(frame, crypto)
	second := a.encryptRelayFrame(frame, crypto)
	if first.Seq != 9 || second.Seq != 10 {
		t.Fatalf("outbound sequences = %d, %d; want 9, 10", first.Seq, second.Seq)
	}
	if frame.Seq != 1 {
		t.Fatalf("encrypting changed the IPC frame sequence to %d", frame.Seq)
	}

	firstNonce := makeNonce(crypto.sendNoncePrefix, first.Seq)
	secondNonce := makeNonce(crypto.sendNoncePrefix, second.Seq)
	if bytes.Equal(firstNonce, secondNonce) {
		t.Fatal("equal IPC sequences produced a repeated outbound nonce")
	}

	for _, encrypted := range []*protocol.Frame{first, second} {
		payloadLength, lengthErr := protocol.PayloadLength(len(encrypted.Payload), 0)
		if lengthErr != nil {
			t.Fatal(lengthErr)
		}
		header := encrypted.HeaderBytes(payloadLength)
		plaintext, err := crypto.aead.Open(
			nil,
			makeNonce(crypto.sendNoncePrefix, encrypted.Seq),
			encrypted.Payload,
			header,
		)
		if err != nil {
			t.Fatalf("decrypt frame with rewritten sequence %d: %v", encrypted.Seq, err)
		}
		if !bytes.Equal(plaintext, frame.Payload) {
			t.Fatalf("decrypted payload = %q, want %q", plaintext, frame.Payload)
		}
	}
}

func TestEncryptRelayFramePreservesPlaintextInput(t *testing.T) {
	crypto, err := newCryptoSession(
		bytes.Repeat([]byte{0x11}, 32),
		bytes.Repeat([]byte{0x22}, 16),
		bytes.Repeat([]byte{0x33}, 16),
	)
	if err != nil {
		t.Fatalf("new crypto session: %v", err)
	}

	payload := []byte(`{"prompts":[{"id":"prompt-1"}]}`)
	frame := &protocol.Frame{
		Version: 1,
		Type:    protocol.TypeInteractivePromptList,
		Seq:     42,
		Payload: append([]byte(nil), payload...),
	}

	encrypted := encryptRelayFrameWithSequence(frame, crypto)

	if frame.Flags != 0 {
		t.Fatalf("plaintext frame flags mutated to 0x%02x", frame.Flags)
	}
	if !bytes.Equal(frame.Payload, payload) {
		t.Fatal("plaintext frame payload was mutated")
	}
	if encrypted == frame {
		t.Fatal("expected a distinct encrypted frame")
	}
	if encrypted.Flags&protocol.FlagEncrypted == 0 {
		t.Fatal("encrypted frame is missing encrypted flag")
	}
	if bytes.Equal(encrypted.Payload, payload) {
		t.Fatal("encrypted payload unexpectedly matches plaintext")
	}

	timed := &protocol.Frame{Version: 1, Type: protocol.TypeOutput, Flags: protocol.FlagOutputTiming, Seq: 43}
	if got := encryptRelayFrameWithSequence(timed, crypto); got.Flags != protocol.FlagEncrypted|protocol.FlagOutputTiming {
		t.Fatalf("lost timing flag on encrypted output: %x", got.Flags)
	}

	nonce := makeNonce(crypto.sendNoncePrefix, encrypted.Seq)
	payloadLength, lengthErr := protocol.PayloadLength(len(encrypted.Payload), 0)
	if lengthErr != nil {
		t.Fatal(lengthErr)
	}
	header := encrypted.HeaderBytes(payloadLength)
	decrypted, err := crypto.aead.Open(nil, nonce, encrypted.Payload, header)
	if err != nil {
		t.Fatalf("decrypt encrypted frame: %v", err)
	}
	if !bytes.Equal(decrypted, payload) {
		t.Fatalf("decrypted payload = %q, want %q", decrypted, payload)
	}
}

func TestUpdatePendingApprovalSyncsRelayState(t *testing.T) {
	var got PendingStatePayload
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/pending/device-1" {
			t.Fatalf("unexpected path: %s", r.URL.Path)
		}
		body, err := io.ReadAll(r.Body)
		if err != nil {
			t.Fatalf("read body: %v", err)
		}
		if err := json.Unmarshal(body, &got); err != nil {
			t.Fatalf("unmarshal body: %v", err)
		}
		w.WriteHeader(http.StatusNoContent)
	}))
	defer server.Close()

	a := &Agent{
		relayBaseURL:     server.URL + "/connect",
		state:            &State{DeviceID: "device-1"},
		credentials:      testRelayCredentials(t, "device-1"),
		pendingApprovals: map[string]ApprovalNotificationPayload{},
		pendingPrompts:   map[string]RemoteInteractivePrompt{},
	}

	payload, err := json.Marshal(ApprovalNotificationPayload{
		RequestID:      "req-1",
		Command:        "git push",
		FlaggedCommand: "git push --force",
		TabTitle:       "Claude",
		ToolName:       "Claude Code",
	})
	if err != nil {
		t.Fatalf("marshal approval payload: %v", err)
	}

	a.updatePendingApproval(context.Background(), payload)

	if len(got.Approvals) != 1 {
		t.Fatalf("expected 1 approval, got %d", len(got.Approvals))
	}
	if got.Approvals[0].RequestID != "req-1" {
		t.Fatalf("unexpected request id: %s", got.Approvals[0].RequestID)
	}
}

func TestLegacyPushLocationUsesRepositoryAndOneContext(t *testing.T) {
	for _, tt := range []struct {
		tab, repository, branch, directory, want string
	}{
		{"Build", "Chau7", "main", "/srv/chau7", "Chau7 · Build"},
		{"chau7", "Chau7", "feature", "/srv/chau7", "Chau7 · feature"},
		{"Chau7", "Chau7", "", "", "Chau7"},
		{"", "", "", " /srv/chau7/ ", "chau7"},
		{"", "", "", "/", ""},
	} {
		if got := locationSummary(tt.tab, tt.repository, tt.branch, tt.directory); got != tt.want {
			t.Errorf("locationSummary(%q, %q, %q, %q) = %q, want %q", tt.tab, tt.repository, tt.branch, tt.directory, got, tt.want)
		}
	}
}

func TestFailedPushStaysEligibleForRetry(t *testing.T) {
	attempts := 0
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.HasPrefix(r.URL.Path, "/push/notify/") {
			w.WriteHeader(http.StatusNoContent)
			return
		}
		attempts++
		if attempts == 1 {
			// e.g. the relay's new fail-loud response when APNs is unconfigured.
			w.WriteHeader(http.StatusBadGateway)
			return
		}
		w.WriteHeader(http.StatusNoContent)
	}))
	defer server.Close()

	a := &Agent{
		relayBaseURL: server.URL + "/connect",
		state:        &State{DeviceID: "device-1"},
		credentials:  testRelayCredentials(t, "device-1"),
		// Default state is push-eligible (background) — no clientState needed.
		currentClientAppState: "background",
		notifiedApprovalIDs:   map[string]time.Time{},
		notifiedPromptIDs:     map[string]time.Time{},
		notifiedEventKeys:     map[string]time.Time{},
	}

	approval := ApprovalNotificationPayload{
		RequestID:      "req-1",
		Command:        "git push",
		FlaggedCommand: "git push",
	}

	a.emitApprovalPush(context.Background(), approval)
	if attempts != 1 {
		t.Fatalf("expected first push attempt, got %d", attempts)
	}
	// The failed attempt must not poison the dedup set: a flush retries it.
	a.emitApprovalPush(context.Background(), approval)
	if attempts != 2 {
		t.Fatalf("failed push must stay eligible for retry, attempts=%d", attempts)
	}
	// Once delivered, further emits dedup.
	a.emitApprovalPush(context.Background(), approval)
	if attempts != 2 {
		t.Fatalf("delivered push must dedup, attempts=%d", attempts)
	}
}

func TestStateVersionAdoptsMacSpineSeq(t *testing.T) {
	var got PendingStatePayload
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(r.Body)
		if err != nil {
			t.Fatalf("read body: %v", err)
		}
		if err := json.Unmarshal(body, &got); err != nil {
			t.Fatalf("unmarshal body: %v", err)
		}
		w.WriteHeader(http.StatusNoContent)
	}))
	defer server.Close()

	a := &Agent{
		relayBaseURL:     server.URL + "/connect",
		state:            &State{DeviceID: "device-1"},
		credentials:      testRelayCredentials(t, "device-1"),
		pendingApprovals: map[string]ApprovalNotificationPayload{},
		pendingPrompts:   map[string]RemoteInteractivePrompt{},
	}

	// A Mac payload carrying spine_seq: state_version adopts it.
	seq := uint64(4200)
	payload, err := json.Marshal(ApprovalNotificationPayload{
		RequestID:      "req-1",
		Command:        "git push",
		FlaggedCommand: "git push",
		SpineSeq:       &seq,
	})
	if err != nil {
		t.Fatalf("marshal approval payload: %v", err)
	}
	a.updatePendingApproval(context.Background(), payload)
	if got.StateVersion != 4200 {
		t.Fatalf("state_version should adopt the Mac spine seq, got %d", got.StateVersion)
	}

	// A seq-less sync (e.g. an iOS-triggered clear) must still move the
	// version strictly forward.
	a.clearPendingApproval(context.Background(), "req-1")
	if got.StateVersion != 4201 {
		t.Fatalf("seq-less sync must fall back to increment, got %d", got.StateVersion)
	}

	// A stale/lower spine seq never moves the version backwards.
	stale := uint64(1000)
	payload, err = json.Marshal(ApprovalNotificationPayload{
		RequestID:      "req-2",
		Command:        "ls",
		FlaggedCommand: "ls",
		SpineSeq:       &stale,
	})
	if err != nil {
		t.Fatalf("marshal stale payload: %v", err)
	}
	a.updatePendingApproval(context.Background(), payload)
	if got.StateVersion != 4202 {
		t.Fatalf("stale spine seq must not regress the version, got %d", got.StateVersion)
	}
}

func TestClearPendingApprovalRemovesItFromRelayState(t *testing.T) {
	var got PendingStatePayload
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(r.Body)
		if err != nil {
			t.Fatalf("read body: %v", err)
		}
		if err := json.Unmarshal(body, &got); err != nil {
			t.Fatalf("unmarshal body: %v", err)
		}
		w.WriteHeader(http.StatusNoContent)
	}))
	defer server.Close()

	a := &Agent{
		relayBaseURL: server.URL + "/connect",
		state:        &State{DeviceID: "device-1"},
		credentials:  testRelayCredentials(t, "device-1"),
		pendingApprovals: map[string]ApprovalNotificationPayload{
			"req-1": {RequestID: "req-1", Command: "git push"},
		},
		pendingPrompts: map[string]RemoteInteractivePrompt{},
	}

	a.clearPendingApproval(context.Background(), "req-1")

	if len(got.Approvals) != 0 {
		t.Fatalf("expected cleared approvals, got %d", len(got.Approvals))
	}
}

func TestApprovalResultClearsPendingApprovalFromMac(t *testing.T) {
	a := &Agent{
		state: &State{DeviceID: "device-1"},
		pendingApprovals: map[string]ApprovalNotificationPayload{
			"req":   {RequestID: "req"},
			"other": {RequestID: "other"},
		},
	}
	a.handleIPCFrame(context.Background(), &protocol.Frame{
		Type:    protocol.TypeApprovalResult,
		Payload: []byte(`{"request_id":"req","approved":true,"accepted":true}`),
	})
	a.waitForRelayWork()
	if _, exists := a.pendingApprovals["req"]; exists {
		t.Fatal("confirmed request still pending")
	}
	if _, exists := a.pendingApprovals["other"]; !exists {
		t.Fatal("confirmation removed another request")
	}
}

func TestConfirmPendingPairPreservesTrustWhenSaveFails(t *testing.T) {
	a, iosPub := makePairTestAgent(t)
	a.setPendingPair("Unsaved Phone", iosPub)
	a.currentIOSPub = iosPub
	// A directory cannot be atomically replaced by the state file.
	a.statePath = t.TempDir()
	before, err := json.Marshal(a.state)
	if err != nil {
		t.Fatal(err)
	}
	if a.confirmPendingPairWithIdentity(fixtureUUID) {
		t.Fatal("pairing succeeded without saving state")
	}
	after, err := json.Marshal(a.state)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(before, after) {
		t.Fatalf("failed persistence changed trusted state: %s", after)
	}
	if a.currentPeerID != "" {
		t.Fatal("failed persistence selected a trusted peer")
	}
	if a.pairRequestRejection(PairRequestPayload{IOSPub: iosPub}, time.Now()) == "" {
		t.Fatal("unsaved identity became authorized")
	}
}

func TestPairingRequiresMachineIdentity(t *testing.T) {
	a, iosPub := makePairTestAgent(t)
	a.setPendingPair("Phone", iosPub)
	a.currentIOSPub = iosPub
	if a.confirmPendingPairWithIdentity(func() (string, error) { return "", os.ErrNotExist }) {
		t.Fatal("new pairing accepted without machine identity")
	}
	if a.currentPeerID != "" || a.state.FindPairedDeviceByPublicKey(iosPub) != nil {
		t.Fatal("failed pairing granted trust")
	}
	if _, err := os.Stat(a.statePath); !os.IsNotExist(err) {
		t.Fatalf("unexpected state after identity failure: %v", err)
	}
}

func TestKnownPeerRepairDoesNotRequireWritableState(t *testing.T) {
	a, iosPub := makePairTestAgent(t)
	a.setPendingPair("Known Phone", iosPub)
	a.currentIOSPub = iosPub
	if !a.confirmPendingPairWithIdentity(fixtureUUID) {
		t.Fatal("initial pairing failed")
	}
	trusted, err := json.Marshal(a.state)
	if err != nil {
		t.Fatal(err)
	}
	a.statePath = t.TempDir()
	a.currentPeerID = ""
	a.setPendingPair("Changed Name", iosPub)
	if !a.confirmPendingPair() {
		t.Fatal("already trusted repair must not require a new state write")
	}
	after, err := json.Marshal(a.state)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(trusted, after) {
		t.Fatal("repair mutated trusted state before persistence")
	}
	if a.currentPeerID == "" {
		t.Fatal("repair did not recover the trusted peer")
	}
}

func TestRelayHeartbeat(t *testing.T) {
	for _, reply := range []bool{true, false} {
		t.Run(fmt.Sprintf("reply=%t", reply), func(t *testing.T) {
			ctx, cancel := context.WithTimeout(t.Context(), 5*time.Second)
			defer cancel()
			pings := make(chan struct{}, 2)
			server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
				peer, err := websocket.Accept(w, r, &websocket.AcceptOptions{
					OnPingReceived: func(context.Context, []byte) bool {
						select {
						case pings <- struct{}{}:
						default:
						}
						return reply
					},
				})
				if err != nil {
					t.Errorf("accept: %v", err)
					return
				}
				defer func() { _ = peer.CloseNow() }()
				if _, _, err := peer.Read(ctx); err == nil {
					t.Error("heartbeat sent an application frame")
				}
			}))
			defer server.Close()
			conn, _, err := websocket.Dial(ctx, "ws"+strings.TrimPrefix(server.URL, "http"), nil) //nolint:bodyclose // Dial owns the response body.
			if err != nil {
				t.Fatal(err)
			}
			defer func() { _ = conn.CloseNow() }()
			result := make(chan error, 1)
			go func() {
				result <- (&Agent{}).readRelay(ctx, conn, 10*time.Millisecond, 500*time.Millisecond)
			}()
			want := "timeout"
			if reply {
				// Seeing a second ping proves the first pong unblocked the reader.
				for range 2 {
					select {
					case <-pings:
					case <-ctx.Done():
						t.Fatal("no heartbeat")
					}
				}
				cancel()
				want = "cancelled"
			}
			select {
			case err := <-result:
				if got := relayDisconnectKind(err); got != want {
					t.Fatalf("read ended with %s, want %s", got, want)
				}
				if !reply && (len(pings) != 1 || ctx.Err() != nil) {
					t.Fatal("missing pong did not end just the idle connection")
				}
			case <-time.After(3 * time.Second):
				t.Fatal("heartbeat did not stop the reader")
			}
		})
	}
}

func TestRelayDisconnectKind(t *testing.T) {
	for _, tt := range []struct {
		err  error
		want string
	}{
		{context.Canceled, "cancelled"},
		{context.DeadlineExceeded, "timeout"},
		{websocket.CloseError{Code: websocket.StatusGoingAway, Reason: "private peer text"}, "websocket_close"},
		{io.EOF, "eof"},
		{fmt.Errorf("read: %w", io.ErrUnexpectedEOF), "eof"},
		{&net.DNSError{IsNotFound: true}, "dns"},
		{net.ErrClosed, "transport_error"},
	} {
		if got := relayDisconnectKind(tt.err); got != tt.want {
			t.Errorf("relayDisconnectKind(%T) = %q, want %q", tt.err, got, tt.want)
		}
	}
}
