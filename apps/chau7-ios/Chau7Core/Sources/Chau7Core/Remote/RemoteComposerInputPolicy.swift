/// Rules for sending text from the terminal composer.
public enum RemoteComposerInputPolicy {
    public static func shouldSubmit(insertedText: String, isPasting: Bool, holdToSend: Bool) -> Bool {
        !holdToSend && !isPasting && insertedText == "\n"
    }

    /// A single line of printable input that the host can forward as typed text.
    public static func canTypeWithoutReturn(_ text: String) -> Bool {
        !text.isEmpty && text.utf8.count <= 16384 && !text.contains(where: \.isNewline)
            && text.unicodeScalars.allSatisfy { $0.value >= 0x20 && !(0x7F ... 0x9F).contains($0.value) }
    }

    public enum FocusChange: Equatable, Sendable { case takeKeyboard, releaseKeyboard }

    /// What the text view must do so that it holds the keyboard exactly when the
    /// screen asked for it. `nil` when it already matches.
    public static func focusChange(requested: Bool, isFirstResponder: Bool) -> FocusChange? {
        guard requested != isFirstResponder else { return nil }
        return requested ? .takeKeyboard : .releaseKeyboard
    }
}
