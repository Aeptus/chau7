import Chau7Core
import CryptoKit
import Foundation
import os

private let log = Logger(subsystem: "ch7", category: "RemotePairingStore")

/// Keychain-backed persistence for pairing material: the device's long-lived
/// Curve25519 private key, the paired Mac's public key, the pairing payload, and
/// the trusted-identity record used for silent reconnects.
///
/// Extracted from `RemoteClient` so that key storage (and the raw Keychain
/// account names) live behind one cohesive type instead of being scattered
/// through the connection logic as inline string literals.
enum RemotePairingStore {
    private enum Key {
        static let iosPrivateKey = "ios_private_key"
        static let macPublicKey = "mac_public_key"
        static let pairingPayload = "pairing_payload"
        static let trustedIdentity = "trusted_pairing_identity"
        static let phoneRelayCredential = "phone_relay_credential"
    }

    // MARK: - Device key

    enum DeviceKeyDecision: Equatable {
        case use(Data)
        case mint
        /// The Keychain cannot be read yet; the stored key may well exist.
        /// Minting now would replace this device's identity and break every
        /// pairing, so the caller must retry once protected data is available.
        case retryLater
    }

    static func deviceKeyDecision(for result: KeychainStore.ReadResult) -> DeviceKeyDecision {
        switch result {
        case let .found(data) where (try? Curve25519.KeyAgreement.PrivateKey(rawRepresentation: data)) != nil:
            .use(data)
        case .found, .notFound:
            .mint
        case .unavailable:
            .retryLater
        }
    }

    /// The persisted device key, minting and storing one on first launch.
    /// Returns nil while the Keychain is locked.
    static func loadOrCreateIOSKey() -> Curve25519.KeyAgreement.PrivateKey? {
        switch deviceKeyDecision(for: KeychainStore.read(key: Key.iosPrivateKey)) {
        case let .use(data):
            return try? Curve25519.KeyAgreement.PrivateKey(rawRepresentation: data)
        case .mint:
            let key = Curve25519.KeyAgreement.PrivateKey()
            guard KeychainStore.save(key: Key.iosPrivateKey, data: key.rawRepresentation) else {
                log.error("Could not persist the device key; retrying on next foreground")
                return nil
            }
            return key
        case .retryLater:
            return nil
        }
    }

    private static func persist(key: String, data: Data, label: String) {
        if !KeychainStore.save(key: key, data: data) {
            log.error("Could not persist the \(label, privacy: .public) to the Keychain")
        }
    }

    // MARK: - Mac public key

    static func loadMacPublicKey() -> Curve25519.KeyAgreement.PublicKey? {
        guard let data = KeychainStore.load(key: Key.macPublicKey) else { return nil }
        return try? Curve25519.KeyAgreement.PublicKey(rawRepresentation: data)
    }

    static func saveMacPublicKey(_ data: Data) {
        persist(key: Key.macPublicKey, data: data, label: "Mac public key")
    }

    static func deleteMacPublicKey() {
        _ = KeychainStore.delete(key: Key.macPublicKey)
    }

    // MARK: - Pairing payload

    static func loadPairing() -> PairingInfo? {
        guard let data = KeychainStore.load(key: Key.pairingPayload) else { return nil }
        return try? RemoteJSON.decoder.decode(PairingInfo.self, from: data)
    }

    /// Persists the pairing payload, or clears both the payload and trusted
    /// identity when `info` is `nil` (the two are only valid together).
    static func savePairing(_ info: PairingInfo?) {
        guard let info, let data = try? RemoteJSON.encoder.encode(info) else {
            _ = KeychainStore.delete(key: Key.pairingPayload)
            _ = KeychainStore.delete(key: Key.trustedIdentity)
            return
        }
        persist(key: Key.pairingPayload, data: data, label: "pairing payload")
    }

    // MARK: - This phone's relay credential

    static func loadPhoneRelayCredential() -> RemotePhoneRelayCredential? {
        guard let data = KeychainStore.load(key: Key.phoneRelayCredential) else { return nil }
        return try? RemoteJSON.decoder.decode(RemotePhoneRelayCredential.self, from: data)
    }

    static func savePhoneRelayCredential(_ credential: RemotePhoneRelayCredential?) {
        guard let credential, let data = try? RemoteJSON.encoder.encode(credential) else {
            _ = KeychainStore.delete(key: Key.phoneRelayCredential)
            return
        }
        persist(key: Key.phoneRelayCredential, data: data, label: "phone relay credential")
    }

    // MARK: - Trusted identity

    static func loadTrustedIdentity() -> TrustedPairingIdentity? {
        guard let data = KeychainStore.load(key: Key.trustedIdentity) else { return nil }
        return try? RemoteJSON.decoder.decode(TrustedPairingIdentity.self, from: data)
    }

    static func saveTrustedIdentity(_ identity: TrustedPairingIdentity) {
        guard let data = try? RemoteJSON.encoder.encode(identity) else { return }
        persist(key: Key.trustedIdentity, data: data, label: "trusted identity")
    }
}

// MARK: - Payload validation

/// Outcome of validating a pairing payload: a decoded `PairingInfo` or a
/// specific, human-readable problem. A dedicated enum (rather than `Result`)
/// avoids conforming `String` to `Error` just to carry the message.
enum PairingValidationResult {
    case success(PairingInfo)
    case failure(String)
}

/// Validates a scanned pairing payload and reports specific problems.
enum PairingPayloadValidator {
    static func validate(_ raw: String, now: Date = Date()) -> PairingValidationResult {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            return .failure("Scan the pairing code shown on your Mac.")
        }
        let info: PairingInfo
        do {
            info = try JSONDecoder().decode(PairingInfo.self, from: Data(trimmed.utf8))
        } catch DecodingError.keyNotFound(let key, _) {
            return missingField(key.stringValue)
        } catch DecodingError.valueNotFound(_, let context), DecodingError.typeMismatch(_, let context) {
            if let key = context.codingPath.last { return missingField(key.stringValue) }
            return .failure("Scan a fresh pairing code from the Remote panel on your Mac.")
        } catch {
            return .failure("That doesn't look like a Chau7 pairing code. Scan a fresh secure QR from the Remote panel on your Mac.")
        }

        for (value, key) in [
            (info.relayURL, "relay_url"), (info.deviceID, "device_id"), (info.macPub, "mac_pub"),
            (info.pairingCode, "pairing_code"), (info.expiresAt, "expires_at")
        ] where value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            return missingField(key)
        }

        // Fail closed: an expiry that cannot be read must not pass as valid.
        guard let expiry = parseDate(info.expiresAt) else {
            return .failure("The pairing code's expiry couldn't be read. Generate a fresh code on your Mac.")
        }
        if expiry < now {
            return .failure("This pairing code has expired. Generate a new one on your Mac.")
        }

        guard let relay = URLComponents(string: info.relayURL), relay.scheme?.lowercased() == "wss",
              let host = relay.host, !host.isEmpty, relay.url != nil else {
            return .failure("Relay URL must use wss:// (encrypted transport). Generate a fresh code on your Mac.")
        }

        guard RelayToken.make(pairing: info, role: "ios", scope: "connect") != nil else {
            return .failure("This pairing needs a provisioned relay credential. Scan a fresh QR code from your Mac.")
        }
        return .success(info)
    }

    private static func missingField(_ key: String) -> PairingValidationResult {
        let labels = [
            "relay_url": "relay URL", "device_id": "device ID", "mac_pub": "Mac key",
            "pairing_code": "pairing code", "expires_at": "expiry"
        ]
        guard let label = labels[key] else {
            return .failure("The pairing code couldn't be read. Generate a fresh code on your Mac.")
        }
        return .failure("The pairing code is missing its \(label). Generate a fresh code on your Mac.")
    }

    private static func parseDate(_ value: String) -> Date? {
        let withFractional = ISO8601DateFormatter()
        withFractional.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let date = withFractional.date(from: value) { return date }
        return ISO8601DateFormatter().date(from: value)
    }
}
