# Remote UX

This document captures the product-level remote-control scope for the iOS companion app.

The transport and payload contract live in
[../../../services/chau7-remote/docs/PROTOCOL.md](../../../services/chau7-remote/docs/PROTOCOL.md).

## Scope (v1)

- Live terminal output streaming
- Simple input with a Send button
- Tap-to-send by default, with a setting to require hold-to-send
- Send presses Return by default
- Terminal shortcuts for typing text and operating TUI menus
- Accountless pairing by scanning the Mac's QR code
- Live Activity / Dynamic Island status for the most relevant remote AI task
- Support for multiple Macs in the iOS app

## Non-Goals (v1)

- File transfer
- Clipboard sync
- Multi-user collaboration

## Live Activity Behavior

- macOS is the source of truth for remote AI task state
- macOS exports one distilled activity payload over the remote-control channel
- iOS renders one Live Activity for the highest-priority remote task instead of mirroring every tab
- Action URLs from the Live Activity route back into the app and reuse the remote control paths for open, tab switch, and approvals

## Activity Prioritization

- `waiting_input` wins over generic running work
- `completed` and `failed` are short-lived end states
- iOS should not re-infer AI state from tab output once an activity payload exists

## Pairing UX

- Pairing is accountless
- The Mac's QR code carries relay URL, device ID, public key, pairing code, expiry, and the relay credential
- iOS accepts that payload only by scanning the QR code; the credential is never put on a clipboard
- The previous pairing is kept until the Mac accepts the new one; success is shown only then
- Settings offers "Forget this Mac", and an explicit Disconnect holds until the user taps Connect
- Payload validation reports specific errors (missing field, expired code, unreadable text)


## Session picker

- The session selector opens a searchable sheet, centered on the open iPhone session.
- Sessions stay grouped by project with alphabetical titles and stable tab IDs. Rows show the session number, provider, branch, and MCP ownership when available.
- Search matches session titles, projects, branches, providers, and tab numbers. Current returns to the open session; Done closes the sheet.
- Refreshes update changed row metadata without returning to the top or re-centering a user who is browsing. Mac focus and input-pane metadata do not invalidate the picker presentation.
- Tapping the already-open session closes the picker without resubscribing to its terminal stream.
- Automatic reconnects keep the last inventory visible, with switching disabled until synchronization completes. An authoritative empty inventory, explicit disconnect, or pairing change clears stale sessions.

## Slash commands and terminal menus

1. Open a terminal running an interactive app such as Codex. Tap the Command (⌘) button to show the terminal shortcuts.
2. Enter `/sta` in the composer, then tap **Type Text**. This sends a single line of text without pressing Return. Hold the button if Hold to Send is enabled. If the pairing, tab, pane or draft changes during the hold, release it and review the command before trying again.
3. In Codex, the completions include `/status` and `/statusline`. Use the shortcut arrows to highlight `/status`, then use the shortcut **Return** to open it. Use **Esc** when the terminal app offers cancellation. **Tab** and **Backspace** go directly to the running terminal app.
4. To check a follow-up menu, type `/model` the same way, then press the shortcut **Return** to open the picker. Move the highlight and press **Esc** to close the picker.

Typing and pasting edit a local draft for the selected tab. Touch and hold the editor to paste. **Send** submits the draft. Return submits when Hold to Send is off and adds a line when it’s on. Shortcut keys go to the Mac immediately.

You can start the next draft while the send indicator spins. Each tab allows one pending submission. If delivery is uncertain, check the terminal before dismissing the warning. You can copy the previous command from the warning if you’ve already started a new draft. The app never resends it automatically.

## Terminal scrolling

- Normal output reaches the complete source scrollback even when each Mac row wraps into several phone-width rows.
- Dragging, bounce, and deceleration remain controlled by UIKit while renderer frames arrive. Scroll destinations coalesce to the latest request per display refresh and are discarded on tab switch or reset.
- With current Mac and iPhone builds, the terminal program receives the iPhone's available columns and rows while the terminal is visible. Rotation, the keyboard, and Text Size change the measured viewport. Opening another tab leaves Mac focus where it was and restores the previous terminal's Mac dimensions.
- The program has one live terminal size. The corresponding Mac pane shows the phone's rows and columns at the Mac's font size, with a temporary side panel in the remaining space. Backgrounding or leaving the phone terminal restores the full Mac pane. A lost connection also releases the size after a short timeout. Viewer sharing keeps the Mac layout and selection.
- Alternate-screen grids always use the selected text size. If a Mac is too old to accept the phone viewport or a grid is larger than the view, pan to reach the remaining cells. Normal terminal output wraps to the phone width.
