import XCTest
@testable import Chau7Core

final class RemoteComposerInputPolicyTests: XCTestCase {
    func testReturnSubmitsOnlyWhenHoldIsOff() {
        XCTAssertTrue(RemoteComposerInputPolicy.shouldSubmit(insertedText: "\n", isPasting: false, holdToSend: false))
        XCTAssertFalse(RemoteComposerInputPolicy.shouldSubmit(insertedText: "\n", isPasting: false, holdToSend: true))
    }

    func testPastedTextNeverSubmitsIncludingSingleNewline() {
        for text in ["\n", "echo hello\n", "first\nsecond\n", "\r\n", "😀\n"] {
            XCTAssertFalse(RemoteComposerInputPolicy.shouldSubmit(insertedText: text, isPasting: true, holdToSend: false))
        }
    }

    func testOrdinaryTypingAndMultilineInsertionsAreNotReturn() {
        for text in ["", "a", "echo hi\n", "\n\n"] {
            XCTAssertFalse(RemoteComposerInputPolicy.shouldSubmit(insertedText: text, isPasting: false, holdToSend: false))
        }
    }

    func testTypeWithoutReturnAcceptsSlashCommandPrefixesAndUnicode() {
        for text in ["/", "/sta", "/review changes", " 世界 👩‍💻 "] {
            XCTAssertTrue(RemoteComposerInputPolicy.canTypeWithoutReturn(text))
        }
    }

    func testTypeWithoutReturnRejectsControlsAndTextBeyondHostLimit() {
        for text in ["", "/status\r", "first\nsecond", "first\u{2028}second", "a\tb", "\u{1B}[A", "\u{7F}"] {
            XCTAssertFalse(RemoteComposerInputPolicy.canTypeWithoutReturn(text))
        }
        let maxLength = String(repeating: "é", count: 8192)
        XCTAssertTrue(RemoteComposerInputPolicy.canTypeWithoutReturn(maxLength))
        XCTAssertFalse(RemoteComposerInputPolicy.canTypeWithoutReturn(maxLength + "a"))
    }

    func testFocusChangeMakesTheTextViewMatchTheRequest() {
        XCTAssertEqual(RemoteComposerInputPolicy.focusChange(requested: true, isFirstResponder: false), .takeKeyboard)
        XCTAssertEqual(RemoteComposerInputPolicy.focusChange(requested: false, isFirstResponder: true), .releaseKeyboard)
        XCTAssertNil(RemoteComposerInputPolicy.focusChange(requested: true, isFirstResponder: true))
        XCTAssertNil(RemoteComposerInputPolicy.focusChange(requested: false, isFirstResponder: false))
    }
}
