import Foundation

/// Little-endian wire fields shared by frames, output chunks and grid snapshots.
extension Data {
    private mutating func appendLE(_ value: some FixedWidthInteger) {
        Swift.withUnsafeBytes(of: value.littleEndian) { append(contentsOf: $0) }
    }

    mutating func appendUInt16LE(_ value: UInt16) {
        appendLE(value)
    }

    mutating func appendUInt32LE(_ value: UInt32) {
        appendLE(value)
    }

    mutating func appendUInt64LE(_ value: UInt64) {
        appendLE(value)
    }

    /// Wire fields can start at odd offsets, e.g. the grid width at byte 5.
    private func readLE<T: FixedWidthInteger>(at offset: Int) throws -> T {
        guard offset >= 0, offset <= count - MemoryLayout<T>.size else {
            throw RemoteFrameError.insufficientData
        }
        return withUnsafeBytes { T(littleEndian: $0.loadUnaligned(fromByteOffset: offset, as: T.self)) }
    }

    func readUInt16LE(at offset: Int) throws -> UInt16 {
        try readLE(at: offset)
    }

    func readUInt32LE(at offset: Int) throws -> UInt32 {
        try readLE(at: offset)
    }

    func readUInt64LE(at offset: Int) throws -> UInt64 {
        try readLE(at: offset)
    }
}
