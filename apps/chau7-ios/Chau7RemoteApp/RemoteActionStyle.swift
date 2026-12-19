import SwiftUI

/// Own the entire target so system button insets don't stack with label padding.
struct RemoteActionStyle: ButtonStyle {
    var tint: Color = .accentColor
    var prominent = true
    var matchRow = false
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.callout.weight(.semibold))
            .multilineTextAlignment(.center)
            .foregroundStyle(prominent ? .white : tint)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .frame(maxWidth: matchRow ? .infinity : nil, minHeight: 44, maxHeight: matchRow ? .infinity : nil)
            .background(tint.opacity(prominent ? 1 : 0.12), in: RoundedRectangle(cornerRadius: 10))
            .contentShape(Rectangle())
            .opacity(isEnabled ? (configuration.isPressed ? 0.7 : 1) : 0.45)
    }
}
