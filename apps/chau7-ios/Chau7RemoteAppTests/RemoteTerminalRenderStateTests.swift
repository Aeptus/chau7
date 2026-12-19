import Chau7Core
import Foundation
import XCTest

final class RemoteTerminalRenderStateTests: XCTestCase {
    func testFoldedCursorUsesMappedCoordinatesAndRejectsInvalidPositions() {
        var display = RemoteTerminalDisplayState(cells: [], clusters: Data(), rowOffsets: [0, 0, 0],
                                                  displayCols: 5, displayRows: 2)
        XCTAssertNil(display.visibleCursor)
        display.cursorVisible = true
        display.cursorCol = 3
        display.cursorRow = 1
        XCTAssertEqual(display.visibleCursor?.column, 3)
        XCTAssertEqual(display.visibleCursor?.row, 1)
        display.cursorCol = 5
        XCTAssertNil(display.visibleCursor)
        display.cursorCol = -1
        XCTAssertNil(display.visibleCursor)
        display.cursorCol = 0
        display.cursorRow = 2
        XCTAssertNil(display.visibleCursor)
    }

    func testFoldedBufferMatchesRust64BitLayout() {
        XCTAssertEqual(MemoryLayout<RustDisplayRowBuffer>.stride, 88)
        XCTAssertEqual(MemoryLayout<RustDisplayRowBuffer>.alignment, 8)
        XCTAssertEqual(MemoryLayout<RustDisplayRowBuffer>.offset(of: \.cursor_col), 80)
        XCTAssertEqual(MemoryLayout<RustDisplayRowBuffer>.offset(of: \.cursor_row), 82)
        XCTAssertEqual(MemoryLayout<RustDisplayRowBuffer>.offset(of: \.cursor_visible), 84)
    }

    func testCopyKeepsGraphemesAndOmitsWideContinuations() {
        let state = makeState(["😀", "", "é"], cols: 3, continuations: [1])
        XCTAssertEqual(state.selectableText, "😀é")
    }

    func testCopyMasksHiddenCells() {
        let state = makeState(["s", "e", "c", "r", "e", "t", "x"], cols: 7,
                              hidden: Set(0 ..< 6))
        XCTAssertEqual(state.selectableText, "      x")
    }

    func testCopyJoinsTheActualGridWrapFlag() {
        let state = makeState(["a", "b", " ", "c", "d", ""], cols: 3, wrapped: [1])
        XCTAssertEqual(state.selectableText, "ab cd")
    }

    func testCopyKeepsHardRowsAndToleratesMissingCells() {
        let state = makeState(["a", "b", "", "c"], cols: 3)
        XCTAssertEqual(state.selectableText, "ab\nc")
    }

    private func makeState(_ text: [String], cols: Int, continuations: Set<Int> = [],
                           hidden: Set<Int> = [], wrapped: Set<Int> = []) -> RemoteTerminalRenderState {
        var clusters = Data()
        let cells = text.enumerated().map { index, text in
            var cell = RustCellData()
            let bytes = Data(text.utf8)
            cell.cluster_offset = UInt32(clusters.count)
            cell.cluster_len = UInt16(bytes.count)
            cell.continuation = continuations.contains(index) ? 1 : 0
            if hidden.contains(index) { cell.flags |= rustCellFlagHidden }
            if index % cols == 0, wrapped.contains(index / cols) { cell.flags |= rustCellFlagWrapped }
            clusters.append(bytes)
            return cell
        }
        return RemoteTerminalRenderState(cells: cells, clusters: clusters, cols: cols,
                                         rows: (cells.count + cols - 1) / cols,
                                         cursorCol: 0, cursorRow: 0, cursorVisible: false,
                                         scrollbackRows: 0, displayOffset: 0)
    }
}

final class RemoteTerminalOutputStoreTests: XCTestCase {
    private func tab(_ id: UInt32) -> RemoteTabDescriptor {
        RemoteTabDescriptor(tabID: id, title: "Session", isActive: false, isMCPControlled: false)
    }

    func testPersistedCursorResumesPendingTextAndSplitScalarOnce() throws {
        var store = RemoteTerminalOutputStore()
        let start = TerminalCursor(stream: UUID(), offset: 7)
        store.replaceSnapshot(Data("a".utf8), for: 1, cursor: start)
        XCTAssertTrue(store.appendDelta(Data([98, 0xC3]), at: start, to: 1))
        let archive = store.archive(tabs: [tab(1)], active: 1)
        store.reset()
        XCTAssertNil(store.positions[1])
        XCTAssertTrue(store.visibleOutput(for: 1).isEmpty)
        store.restore(archive)
        let next = try XCTUnwrap(start.advanced(by: 2))
        XCTAssertFalse(store.appendDelta(Data([0]), at: start, to: 1))
        XCTAssertFalse(store.appendDelta(Data([0]), at: TerminalCursor(stream: UUID(), offset: 9), to: 1))
        XCTAssertTrue(store.appendDelta(Data([0xA9]), at: next, to: 1))
        XCTAssertEqual(store.visibleOutput(for: 1), "abé")
        store.retainVisibleTabs([])
        XCTAssertNil(store.positions[1])
        XCTAssertTrue(store.archive(tabs: [tab(1)], active: 1).entries.isEmpty)
    }

    func testWindowSpanningSeveralFramesAndOverBudgetRejection() {
        let start = TerminalCursor(stream: UUID(), offset: 0)
        var store = RemoteTerminalOutputStore()
        store.replaceSnapshot(Data(), for: 1, cursor: start)
        let bytes = Data(repeating: 65, count: RemoteOutputTuning.maxRetainedBytes)
        XCTAssertFalse(store.appendDelta(bytes + Data([1]), at: start, to: 1))
        XCTAssertTrue(store.appendDelta(bytes, at: start, to: 1))
        XCTAssertEqual(store.visibleOutput(for: 1).utf8.count, bytes.count)
        XCTAssertEqual(store.positions[1], start.advanced(by: bytes.count))
        store.replaceSnapshot(Data("fresh".utf8), for: 1)
        XCTAssertEqual(store.visibleOutput(for: 1), "fresh")
        XCTAssertNil(store.positions[1])
    }

    func testBoundedHistoryPrefersSelectionAndExpires() {
        var store = RemoteTerminalOutputStore()
        let tabs = (1...12).map { tab(UInt32($0)) }
        for item in tabs { store.append(Data("test".utf8), to: item.tabID) }
        store.setGrid(Data([42]), for: 1)
        let archive = store.archive(tabs: tabs, active: 1)
        XCTAssertEqual(archive.entries.first?.grid, Data([42]))
        store.setGrid(Data(repeating: 1, count: TerminalArchive.gridLimit + 1), for: 1)
        XCTAssertNil(store.grid)
        store.restore(archive)
        XCTAssertEqual(store.grid?.data, Data([42]))
        store.replaceSnapshot(Data(), for: 1)
        XCTAssertNil(store.grid)
        XCTAssertEqual(archive.entries.count, 8)
        XCTAssertEqual(archive.entries.first?.tab.tabID, 1)
        XCTAssertTrue(archive.retained(.off, now: Date()).entries.isEmpty)
        XCTAssertTrue(archive.retained(.hour, now: Date().addingTimeInterval(3601)).entries.isEmpty)
        XCTAssertEqual(archive.retained(.day, now: Date().addingTimeInterval(3601)).entries.count, 8)
    }

    func testHistoryFileRejectsWrongPeerCorruptionAndClearsQueuedWrites() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let key = Data(repeating: 7, count: 32)
        let file = TerminalHistoryFile(deviceKey: key, peer: "A", url: url)
        defer { file.clear() }
        var store = RemoteTerminalOutputStore()
        store.append(Data("private transcript".utf8), to: 1)
        let archive = store.archive(tabs: [tab(1)], active: 1)
        try file.write(archive)
        XCTAssertNil(try Data(contentsOf: url).range(of: Data("private transcript".utf8)))
        XCTAssertEqual(try file.read(.hour).entries.first?.text, "private transcript")
        XCTAssertThrowsError(try TerminalHistoryFile(deviceKey: key, peer: "B", url: url).read(.hour))
        try Data([0]).write(to: url)
        XCTAssertNil(file.load(.hour))
        file.save(archive)
        file.clear()
        XCTAssertFalse(FileManager.default.fileExists(atPath: url.path))
    }

    func testPositionedEnvelopeAndCompatibleSubscription() throws {
        let id = try XCTUnwrap(UUID(uuidString: "00112233-4455-6677-8899-aabbccddeeff"))
        let cursor = TerminalCursor(stream: id, offset: 42)
        var data = Data([1]) + withUnsafeBytes(of: id.uuid) { Data($0) }
        data += Data([42, 0, 0, 0, 0, 0, 0, 0])
        data += Data("abc".utf8)
        let packet = try XCTUnwrap(PositionedTerminalBytes(data))
        XCTAssertTrue(packet.delta)
        XCTAssertEqual(packet.cursor, cursor)
        XCTAssertEqual(packet.bytes, Data("abc".utf8))
        XCTAssertNil(PositionedTerminalBytes(Data(data.prefix(24))))
        XCTAssertNil(TerminalCursor(stream: id, offset: .max).advanced(by: 1))
        let request = TerminalSubscription(tab: 1, viewport: nil, subscribe: true, resume: cursor)
        let encoded = try JSONEncoder().encode(request)
        XCTAssertEqual(try JSONDecoder().decode(RemoteTabSwitchPayload.self, from: encoded).tabID, 1)
        struct Request: Decodable { let resume: TerminalCursor }
        XCTAssertEqual(try JSONDecoder().decode(Request.self, from: encoded).resume, cursor)
        let ready = try JSONEncoder().encode(TerminalReady(sessionID: "abc"))
        XCTAssertEqual(try JSONDecoder().decode(RemoteSessionReadyPayload.self, from: ready).sessionID, "abc")
    }

    func testAppendJoinsUTF8ScalarSplitAcrossOutputFramesAndFlushes() {
        var store = RemoteTerminalOutputStore()
        store.append(Data([0xC3]), to: 7)
        _ = store.flushPendingOutput(for: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "")

        store.append(Data([0xA9]), to: 7)
        _ = store.flushPendingOutput(for: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "é")
    }

    func testAppendJoinsFourByteScalarSplitAcrossFrames() {
        var store = RemoteTerminalOutputStore()
        store.append(Data([0xF0, 0x9F]), to: 7)
        store.append(Data([0x98, 0x80]), to: 7)
        _ = store.flushPendingOutput(for: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "😀")
    }

    func testInvalidTrailingBytesStillBecomeReplacementCharacters() {
        var store = RemoteTerminalOutputStore()
        store.append(Data([0xC3]), to: 7)
        store.append(Data([0x78]), to: 7)
        _ = store.flushPendingOutput(for: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "�x")
    }

    func testUTF8SuffixOffsetIsRelativeToWholeFrame() {
        var store = RemoteTerminalOutputStore()
        store.append(Data("abcdefghij".utf8) + Data([0xF0, 0x9F, 0x98]), to: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "abcdefghij")
        store.append(Data([0x80]), to: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "abcdefghij😀")
    }

    func testUTF8SuffixesStayIsolatedBetweenTabsAndSnapshotReplacement() {
        var store = RemoteTerminalOutputStore()
        store.append(Data([0xC3]), to: 7)
        store.append(Data("hello".utf8), to: 8)
        store.replaceSnapshot(Data("reset".utf8), for: 7)
        store.append(Data([0xA9]), to: 7)
        XCTAssertEqual(store.visibleOutput(for: 7), "reset�")
        XCTAssertEqual(store.visibleOutput(for: 8), "hello")
    }

    func testInvalidUTF8PrefixesAreNotHeldIndefinitely() {
        for bytes: [UInt8] in [[0xE0, 0x80], [0xED, 0xA0], [0xF4, 0x90]] {
            var store = RemoteTerminalOutputStore()
            store.append(Data(bytes), to: 7)
            XCTAssertEqual(store.visibleOutput(for: 7), String(decoding: bytes, as: UTF8.self))
        }
    }

    func testRetainedTranscriptRemainsBounded() {
        var store = RemoteTerminalOutputStore()
        let frame = Data(repeating: 0x61, count: RemoteOutputTuning.maxIncomingFrameBytes)
        for _ in 0 ..< 4 {
            store.append(frame, to: 7)
            _ = store.flushPendingOutput(for: 7)
        }
        XCTAssertEqual(store.visibleOutput(for: 7).utf8.count, RemoteOutputTuning.maxRetainedBytes)
    }

    func testFullBufferKeepsTheNewestTailAcrossAmortizedTrims() {
        var store = RemoteTerminalOutputStore()
        // Many small flushes past the cap and its slack: each flush appends,
        // and the visible tail stays exact and ends with the latest output.
        let chunkCount = (RemoteOutputTuning.maxRetainedBytes + RemoteTerminalOutputStore.trimSlackBytes) / 1000 + 50
        for index in 0 ..< chunkCount {
            let chunk = String(format: "%04d", index % 10000) + String(repeating: "x", count: 996)
            store.append(Data(chunk.utf8), to: 7)
            _ = store.flushPendingOutput(for: 7)
        }
        let visible = store.visibleOutput(for: 7)
        XCTAssertEqual(visible.utf8.count, RemoteOutputTuning.maxRetainedBytes)
        XCTAssertTrue(visible.hasSuffix(String(format: "%04d", (chunkCount - 1) % 10000) + String(repeating: "x", count: 996)))
    }
}
