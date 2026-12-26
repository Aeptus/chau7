import Foundation

public enum RemoteFrameError: Error, Sendable {
    case insufficientData
    case invalidLength
    case unsupportedVersion(UInt8)
}

extension RemoteFrameError: LocalizedError {
    public var errorDescription: String? {
        switch self {
        case .insufficientData:
            return "Insufficient data to decode remote frame"
        case .invalidLength:
            return "Remote frame payload length does not match available data"
        case .unsupportedVersion(let v):
            return "Unsupported remote frame version: \(v)"
        }
    }
}

public struct RemoteFrame: Equatable, Sendable {
    public static let headerSize = 20
    public static let flagEncrypted: UInt8 = 0x01
    public static let flagOutputTiming: UInt8 = 0x02

    public let version: UInt8
    public let type: UInt8
    public let flags: UInt8
    public let reserved: UInt8
    public let tabID: UInt32
    public let seq: UInt64
    public let payload: Data

    public init(
        version: UInt8 = 1,
        type: UInt8,
        flags: UInt8 = 0,
        reserved: UInt8 = 0,
        tabID: UInt32,
        seq: UInt64,
        payload: Data
    ) {
        self.version = version
        self.type = type
        self.flags = flags
        self.reserved = reserved
        self.tabID = tabID
        self.seq = seq
        self.payload = payload
    }

    public var frameType: RemoteFrameType? {
        RemoteFrameType(rawValue: type)
    }

    public func encode() -> Data {
        var data = headerBytes(payloadLen: UInt32(payload.count))
        data.append(payload)
        return data
    }

    public func headerBytes(payloadLen: UInt32) -> Data {
        var data = Data(count: Self.headerSize)
        data.withUnsafeMutableBytes { (header: UnsafeMutableRawBufferPointer) in
            header[0] = version
            header[1] = type
            header[2] = flags
            header[3] = reserved
            header.storeBytes(of: tabID.littleEndian, toByteOffset: 4, as: UInt32.self)
            header.storeBytes(of: seq.littleEndian, toByteOffset: 8, as: UInt64.self)
            header.storeBytes(of: payloadLen.littleEndian, toByteOffset: 16, as: UInt32.self)
        }
        return data
    }

    public static func decode(from data: Data) throws -> RemoteFrame {
        guard data.count >= headerSize else {
            throw RemoteFrameError.insufficientData
        }

        return try data.withUnsafeBytes { (bytes: UnsafeRawBufferPointer) in
            guard bytes[0] == 1 else {
                throw RemoteFrameError.unsupportedVersion(bytes[0])
            }
            let length = UInt32(littleEndian: bytes.loadUnaligned(fromByteOffset: 16, as: UInt32.self))
            let end = headerSize + Int(length)
            guard end <= bytes.count else {
                throw RemoteFrameError.invalidLength
            }
            return RemoteFrame(
                version: bytes[0], type: bytes[1], flags: bytes[2], reserved: bytes[3],
                tabID: UInt32(littleEndian: bytes.loadUnaligned(fromByteOffset: 4, as: UInt32.self)),
                seq: UInt64(littleEndian: bytes.loadUnaligned(fromByteOffset: 8, as: UInt64.self)),
                payload: Data(UnsafeRawBufferPointer(rebasing: bytes[headerSize ..< end]))
            )
        }
    }
}

public enum RemoteFrameType: UInt8, CaseIterable, Sendable {
    case hello = 0x01
    case pairRequest = 0x02
    case pairAccept = 0x03
    case pairReject = 0x04
    case sessionReady = 0x05
    case pairingInfo = 0x40
    case sessionStatus = 0x41
    case remoteTelemetry = 0x42
    case clientState = 0x43
    case relayStatus = 0x44
    /// Mac to phone, encrypted: this phone's own relay credential.
    case relayCredential = 0x45
    /// Phone to relay, cleartext: bytes taken in so far. The relay consumes it.
    case relayAck = 0x65
    case tabList = 0x10
    case tabSwitch = 0x11
    case activityState = 0x12
    case activityCleared = 0x13
    case cachedTabList = 0x14
    case interactivePromptList = 0x15
    case output = 0x20
    case input = 0x21
    case snapshot = 0x22
    case terminalGridSnapshot = 0x23
    case keyInput = 0x24
    case checkpointRequest = 0x25
    case interactivePromptResponse = 0x26
    case paneInput = 0x27
    /// Live PTY dimensions of a tab's terminal, so the client can size its own
    /// emulator to the width the terminal actually draws at. A rendering
    /// concern, deliberately not carried on the tab inventory.
    case terminalSize = 0x28
    case terminalViewport = 0x29
    case approvalRequest = 0x50
    case approvalResponse = 0x51
    case notificationEvent = 0x52
    case approvalResult = 0x53
    case ping = 0x30
    case pong = 0x31
    case error = 0x7F
}

// Little-endian `Data` codecs (`appendUInt*LE` / `readUInt*LE`) live in
// `DataLittleEndian.swift` now and are shared by every wire-format type.
