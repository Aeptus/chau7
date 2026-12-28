# Changelog

All notable changes to Chau7 will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Choose Top, Left or Right in View → Tab Bar Position or Settings → Tabs. Changing position updates all windows and saves the choice for next launch. Both sidebars indent tab names beneath their repository headings. The sidebar keeps New Tab in reach while scrolling and can group tabs by repository without changing the saved top bar layout. Use the arrow beside a repository or the Tabs menu to collapse and expand groups without closing terminals.
- Fixed a macOS freeze while inspecting disabled menu items and released obsolete commands after menu changes.
- Keyboard Shortcuts supports assigning keys to the tab overview, Merge All Windows, broadcast and update checks. Remapped number-row actions release their old bindings.
- Edit commands check the focused terminal selection and clipboard. Utility windows no longer create terminals for unrelated commands.
- Localized new commands and kept macOS AutoFill and detected password entry out of broadcast input.
- Reorganized the menus around terminal, tab and window tasks. Search open tabs, reopen a specific closed tab, merge windows and see broadcast destinations before sharing input.
- Fixed long drag selections in full-screen terminal apps stopping after 256 scroll requests or missing the last rows when released during a redraw.

## [0.6.0] - Prepared for release

Chau7 for Apple Silicon now uses Rust and GPUI. Help includes a reading room with links to sources. Remote tabs show SSH hosts, and the proxy keeps optional provider URLs and context identifiers out of startup and transport failure logs.

### Upgrading

- Save your work, quit the previous app normally and keep a backup. Running jobs do not transfer.
- On first launch, choose **Earlier release** for a 0.5.1 workspace or **Development profile** for a separate test profile. Check the preview before importing. The original profiles remain available for rollback.
- Verify your windows, tabs, splits and agent conversations before removing backups. A saved conversation needs its provider history to resume.
- For optional command-line tools, see the [installation instructions](https://github.com/Aeptus/chau7#command-line-tools). The installer leaves existing commands alone. The installed command finds bundled skills from any working directory.

See the [migration and rollback guide](https://github.com/Aeptus/chau7/blob/v0.6.0/docs/rust-port/PRODUCTION-RELEASE.md) for manual recovery and the [privacy disclosure](https://github.com/Aeptus/chau7/blob/v0.6.0/PRIVACY.md) for data locations.

## [0.6.0 development history]

- Production packages now check the executable inventory before signing. The CLI installer runs through Bash and stays outside the five executable files tracked by the updater.

- Parallel reading room CLI tests now use unique temporary directories to prevent intermittent setup failures on macOS.

- The macOS updater can acknowledge multiple Codex panes without session IDs. Each requires its own tab and pane ID on every run.

- The macOS app now includes the Chau7 license, third-party notices and a link to the source revision under `Contents/Resources/licenses/`.

- Proxy startup and transport failure logs omit optional provider URLs and context identifiers. HTTP status diagnostics remain available.

- Audit checks now find disconnected Rust core modules and SwiftUI button styles. Commented or quoted Worker imports no longer hide unused modules.

- Fixed the iOS simulator linker search path for Rust archives containing both Apple Silicon and Intel slices.

- Fixed the SwiftFormat check for the remote frame helpers and their wire-format tests. Encoded frame bytes are unchanged.

- The macOS reading-room acceptance test now sends Return through AppKit to the isolated Help window and checks visible navigation, saved records, review previews and recovery from invalid input. With operator settings enabled it also checks correction preview, discard and experiment inspection.

- In Help, review public proposals with a before-and-after preview, return drafts for changes and confirm signed approvals. Timing & quality can replay pinned experiment evidence and show whether a gain was verified. Both controls require explicit operator configuration. Editing is available only when the configured root exactly matches the selected repository path.

- Switching between a document, its reading list and related evidence in Help now takes fewer calls to Aethyme. The reader still checks that each page belongs to the selected revision.

- Help → Timing & quality shows an optional offline Playground comparison from Aethyme. Precision, recall, grounding and safety include paired counts, missing values and uncertainty when available.

- Help only offers Copy and Insert for a valid review preview. A rejected selection shows the reason.

- In Help, select public citations to preview a review request and copy it or insert it into a confirmed, idle agent tab. Chau7 rechecks the catalogue and destination before inserting a draft. You decide when to submit it.
- The optional Aethyme library remembers up to 24 bookmarks and 24 recent pages per repository. Use Back, Forward, or Clear history. If a clear fails, Help keeps the entries visible so you can retry. Paste a public link to reopen its pinned revision. Timing reports separate Aethyme, resource, repository and CI waits. Bundled Help remains available offline.

- Help avoids copying the same revision twice when recording a page in history.

- Proxy builds trim checkout paths and use UTC commit time by default so the same revision can be rebuilt byte for byte.

- Xcode now reuses the terminal archive across unchanged builds and isolates device and simulator configurations.

- Embedded terminal builds now use literal message filters for smaller binaries. The default SDK still accepts regular expressions in `RUST_LOG`.

- Help uses the configured library’s repository for bookmarks and history.

- Desktop delivery tests now keep their fake CLI immutable and isolate reply settings per test directory.

- Reduced Rust development and test compilation time by restoring Cargo’s default development optimization level. Debug builds may run slower. Release settings are unchanged.

- Reduced proxy allocation for requests and non-streaming responses with known lengths. Chunked and large payloads continue to forward in full.

- Help stops and reaps its operator process on startup failure, timeout or oversized output.

- Proxy routing avoids redundant header reads. HTTP and WebSocket forwarding now filter mixed-case correlation headers consistently.

- Daily statistics use the existing timestamp index. Recent-call reads preserve nullable counters with fewer temporary allocations.

- Help leaves unreadable and newer saved histories untouched. It warns when bookmarks and history are available only in the current window.

- The relay counts live replay entries while expiring them and shares the same pruning logic with push registrations.

- The proxy skips rate calculations when notifications are disabled and avoids decoding Anthropic deltas that cannot contain accounting fields.

- Help rechecks the confirmed draft destination after loading evidence. A delayed response cannot consume a newer selection.

- Live generation rate and usage accounting now share one stream buffer. Large completion events still contribute usage.

- Help restores bookmarks and history using the same read operations, request bounds and retention limit as the live reader.

- The proxy extracts the model and task preview together and avoids building object trees for entire request histories.

- Narrow terminal views now fold rows in the existing snapshot buffer, reducing memory use while rendering remote sessions.

- Help checks page limits before decoding individual citations in a library reply.

- Desktop log and history cleanup skips irrelevant escape patterns and reuses the text buffer.

- Remote frames use a single header write and unaligned little-endian reads. Decoding also supports frame slices with a nonzero start index.

- The proxy scans request bodies once for supported streaming markers.

- SQLite call tracking now reuses prepared insert statements and shares the bindings for common fields.

- Proxy HTTP and WebSocket diagnostics omit upstream queries. Transport failures keep signed URLs out of error responses and call history.

- The proxy now checks project rules without copying every cached rule. Returned triggers are isolated from the cache.

- Task starts, replacements and pending calls commit together. Failed renames and dismissals leave the previous state available for retry. Late calls keep their original task across tab reuse.
- Manual starts refresh project activity. A new session after completion can start a candidate. Task summaries and assessments use the same totals and look up tasks by ID directly.
- The proxy repairs partial upgrades and reports schema failures, corrupt event rows and invalid timestamps. HTTP diagnostics omit provider response bodies.
- Provider metadata and project rule caches have size limits and share concurrent lookups. Clearing metadata prevents stale refills. The analytics queue reserves space for retries and reports overload at ten batches.
- The relay validates restored sockets and handles bearer token spacing consistently. Local development settings document both switches for unauthenticated access.
- The relay releases unused streams, bounds internal payload reads and reuses records from expiry checks. Push deliveries share one APNs token lookup per notification.
- Desktop notifications can read the legacy session index across Python SQLite builds. Remote pairing tests now verify saved state and unavailable machine identity on Linux.
- Removed unused desktop helpers, restricted two helpers to tests and restored unused code warnings in seven modules.

- Worker builds report bundle size and enforce separate budgets for the relay and issue intake.

- On iPhone, evicting buffered telemetry also clears its retry count.

- Task naming reuses a compiled expression to reduce work on each prompt.

- Direct proxy event and recent call reads enforce the existing 200-row page limit.

- The proxy reassigns pending calls in one database operation when a task is confirmed or dismissed.

- Proxy shutdown releases idle analytics connections and WebSocket setup respects request cancellation.

- Manual and timed task confirmations now follow the same activation rules.

- Concurrent viewer share claims select one owner. Task readers now receive independent snapshots.

- The proxy records task completion and assessment together. Failed writes can be retried.

- Repeating a task assessment now leaves the original completion time and outcome intact.

- Separated GitHub delivery from issue intake while preserving rate limit handling.

- The relay normalizes pending state ordering and notification defaults once at intake.

- The relay checks share registry responses before connecting a viewer and rejects malformed registration payloads.

- Removed raw provider and token verification errors from relay and issue intake logs.

- Enabled unused-variable checks for the relay and narrowed internal notification and viewer exports.

- Kept relay authentication and flow control helpers private to their modules.

- Updated the desktop process monitoring inventory to match the active close warning.

- Removed unused desktop process-count, debug-session and trace helpers. The close warning still uses the observed process tree.

- Removed unused proxy declarations and an unused remote notification type. Existing message formats are unchanged.

- The iOS audit catches misplaced main actor annotations on the transport tests before the simulator build.

- On iPhone, start the next draft while the previous command sends. Terminal and approval controls take up less space. Touch and hold the input field to paste. Changing the draft or destination cancels a held send.

- Help skips malformed saved page numbers and rejects invalid revision markers before opening a page.

- iPhone keeps the last terminal view through reconnects. Settings → Terminal History enables encrypted offline reading for up to eight sessions. Saved output stays read-only until the Mac confirms the terminal.

- The Mac can send only the terminal bytes an iPhone missed during a brief disconnect. Older phones still receive full snapshots. Closing a terminal or stopping the agent releases its replay buffer.

- When a Codex tab has no session ID, the updater identifies the tab and explains how to handle a pending MCP launch.

- The macOS updater can verify Codex histories in explicitly approved linked day folders and require specific panes to have unique, resumable conversations.

- Rebuilding transcript metrics in the background refreshes analytics and tab hover cards when records change. Older reads can no longer restore pre-repair figures.

- Repository path lookups now expire and refresh when a nested repository appears. Eviction preserves unsaved edits.

- The snippet manager refreshes files in the background and keeps selection tied to the saved source and repository.

- Session and tab summaries skip unused metadata. Proxy and thread readers skip unrelated columns and still support older databases.

- Compact snippet rows limit preview text and share the full snippet across actions. Quick Commands retain only titles and IDs.

- Quick session actions rank only the visible five. Snippet sorting normalizes each title once per refresh.

- The snippet manager builds only visible rows and preserves scroll position across background refreshes.

- Historical latency rebuilds now read timing data once per page and skip transcript bodies.

- Copying a filename repeatedly refreshes one “Copied” indicator. Switching files clears it immediately.

- Task analytics only report token savings supplied by a matching Aethyme context pack. Ordinary short replies no longer count as savings.

- Log followers stop delivering queued lines when closed and use less memory during bursts of output.

- Timeline, usage and repository snooze dates now follow your selected app language, like SSH sync dates.

- Transcript repair and normal run completion now save latency and usage records through the same transaction logic.

- Versioned model cost estimates use the most specific matching rate and honor pricing overrides in ~/.chau7/pricing.json.

- Snippet file dialogs ignore repeated clicks and late results from older sheets. File loads preserve edits made while waiting.

- Creating, importing, moving, or duplicating a snippet no longer overwrites an existing destination. Copies get a new ID when needed.

- The iOS core library drops unused desktop notification rules, key encoders and duplicate frame handling.

- Manual snippet cleanup reports errors and keeps each file at its original path, even when its ID matches another snippet.

- The macOS app no longer bundles the standalone chau7-md command. Native Markdown preview stays available.

- Startup now keeps legacy snippets when reading or migration fails. A retry preserves newer edits to already migrated files.

- The Mac app avoids duplicating recent proxy events and copying terminal row and text buffers during remote updates.

- Opening a second preview no longer lets a delayed line jump from the previous file move the selection. Failed previews show the requested filename without a stale image badge.

- Restore writes now release invalidated history slots while protecting newer terminal captures and pending deletions from late acknowledgements.

- The documentation map links to archived versions of the Swift audit and GPUI proposal.

- Settings switches now share one visual style and show a pointer when clickable. Disabled switches remain inactive.

- Separated telemetry retention rules from SQLite operations and added a build check for macOS workspace dependencies.

- Relay registrations now survive concurrent updates. Push delivery tracks partial failures, and oversized JSON streams stop at the byte limit. Issue reports only succeed with a valid GitHub issue number.
- Proxy progress skips busy sockets and bounds stream sampling.
- CI now runs issue worker tests when shared relay code changes and rejects expired or mismatched cached checks and build attestations.

- Removed Command Token Optimization (CTO), its input prefix, command wrappers, settings page and its four summary cards, help topic, debug panel and `tab_set_cto` MCP tool. Shell commands now return their original output. New settings exports omit the retired keys. Split tabs keep their repository grouping. Provider usage and cost reports remain available.

- Window opacity now shows the same percentage in the stepper and settings summary, including after repeated adjustments.

- Telemetry skips unreadable turn positions and continues latency and cost backfills past malformed runs.

- Oversized editor settings now stay within the visible control ranges. Importing a disabled clipboard history setting without a size preserves the remembered capacity.

- Recording playback skips invalid timestamps and rejects unsupported versions. Telemetry no longer wraps invalid tab IDs or labels unknown tool statuses as successful.

- Changing Log Prompt Previews now reconfigures the analytics proxy. Settings changes wait for the previous helper off the UI thread and discard stale status updates.

- The analytics proxy reports invalid startup options before opening its database. Chau7 stops retrying invalid settings and still restarts the proxy after a crash.

- Tabs and hover cards now load only the logo they need and share identical artwork.

- The token optimizer now initializes regexes with the Rust standard library and only uses temporary-file fixtures in tests.

- Removed unused snippet and diagnostic helpers, stopped duplicating watched history paths, and added a check for disconnected GPUI modules.

- Removed unused internal macOS helpers and added a check for unreferenced core exports. The app keeps the same configuration names and defaults.

- Dragging across a full-screen terminal app reuses unchanged rows and stops taking selection snapshots after an ambiguous redraw.

- Terminal selections follow the pointer back to the starting cell and finish where you release, even when frames are delayed or the pointer crosses into a neighboring panel. Dragging no longer triggers shell output processing on every move.

- Build the proxy and remote helpers bundled with Chau7 for macOS using Go 1.27.5.

- Find stops refreshing idle terminals when the selected match is visible. Screen and print frames share highlight positions.

- The recent command picker keeps the newest run by execution time, even after importing older history. Filtering by folder finds commands that also ran elsewhere or fell outside the global list.

- Settings search counts matching sections in one pass. Editor auto-indent avoids copying the document prefix and handles cursor offsets inside Unicode characters.

- Terminal Find highlights regular expressions and whole words in previews and stops reading scrollback once it finds 400 matches.

- History and live log readers keep records written during startup and handle a gap during log rotation. Blank lines and CRLF endings no longer crowd records out of the initial history.

- Notifications name the tab and repository they come from: the tab and status are the bold title, the repository and agent the subtitle, and the agent's message the body, tidied and shortened. A tab's notifications group together in Notification Center. New installs keep notifications on screen until dismissed, and Settings explains how to do that when macOS hides them after a few seconds.

- When a restored Codex conversation can no longer be resumed because its history file is gone, name the folder that held it and the folder that no longer exists, such as a deleted month under ~/.codex/sessions.

- Keep the conversation a restored tab just failed to resume in its recovery details, instead of an older one saved on an earlier restore.

- Show the iPhone's live terminal grid at the Mac's font size, with a temporary side panel in the extra space. The pane fills its usual space again when the iPhone leaves.

- Size live terminal programs to the iPhone's viewport so they redraw at a readable text size. Keep iPhone tab selection and live output independent of Mac focus. Restore the Mac's terminal size when the phone leaves. Older Mac hosts support panning at the configured text size.

- Open slash-command suggestions on iPhone with Type Text, then use terminal shortcuts to navigate, confirm, or cancel.

- Keep iPhone decision cards visible while replies are pending. Show when the Mac confirms an approval and offer Check Again when confirmation is missing.

- Submit Codex replies made on iPhone after the selected answer reaches its editor.

- Fit full-screen terminal apps to the iPhone’s width while preserving their cursor and layout. Choose Actual Size to read wide layouts at your configured text size and pan across them.

- Record the type and duration of remote relay disconnects to make connection problems easier to diagnose.

- Keep AI notification messages out of the application log while retaining event type and tool for diagnostics.

- Clear orange terminal tab highlights when the owning session resolves an approval or answers a question, including when alerts are muted or the response comes much later. Correlate Claude tool results with approval requests, and keep a tab highlighted until its open prompts are answered.

- Keep the tab bar steady when switching to a visible tab, and scroll only as far as needed to reveal an off-screen tab.

- Keep the Markdown editor visible while a tab hover card is waiting to appear, avoiding a needless switch to its fallback renderer.

- Open new side panes at one quarter of the space of the focused pane, and preserve indentation in Markdown code blocks.

- Keep iPhone terminal drafts with their tabs, enlarge input controls, and improve hold-to-send accessibility and keyboard labeling.

- Give slow iPhone connections more time to establish a session with the Mac, and explain when the Mac did not respond after retries.

- Send iPhone answers to the active Codex question editor. The phone waits for confirmation. Older Mac hosts and unverified Codex screens cannot receive a choice as raw keyboard input.

- Make iPhone approval and input alerts easier to scan, use the Chau7 logo on Live Activities, and fit more repository sessions in the picker with compact rows and pinned group headings.

- Show Claude Code API failures with their reason and keep the completed turn green when Claude later sends its idle reminder.

- Show green for a finished AI turn, orange for a question or approval, and red for a failed turn. Claude Code's normal turn completion now triggers a notification. Chau7 reads terminal Codex errors from the session log and removes the waiting highlight when the question is answered.

- Keep tabs whose Codex conversation was archived by Codex. Codex moves an archived conversation out of its live session folder; Chau7 then treated the tab's conversation as lost, and the production updater refused to run while any such tab was open. Now the tab reopens as a plain shell with a notice that Codex archived its conversation, the tab keeps its conversation id and its `codex resume <id>` command, and it resumes on the next restore after `codex unarchive <id>`. The updater lists these tabs with their conversation ids and no longer stops for them. A conversation that is in neither Codex folder is still reported as unavailable and still stops the updater.

- Show Codex's new questions on the iPhone. Codex now asks with `request_user_input_async`, which keeps working while it waits; the Mac only looked for a question on the terminal screen, and only when its wording matched a short keyword list, so most of these never reached the phone. The Mac now reads the question and its suggested answers from Codex's session log and sends them as a prompt card. Chau7 opens the Codex question editor before sending a selected or typed answer and waits for Codex to confirm the reply. A question with no suggested answers gets a card with just the answer field, worded as a question to answer. The card clears when Codex records the reply or closes the question. If Chau7 cannot verify the editor is open, the phone keeps the answer available for retry and shows where to answer. When Codex asks several questions at once, or lists more than nine answers, the tab shows as waiting on the phone without a card; answer those from the terminal view.

- Fix typing in the iPhone app's terminal input. The keyboard button did nothing, and a keyboard opened by tapping the field closed again as soon as the screen refreshed, which with a live terminal is almost at once. The field also scrolled its own text out of view when a draft wrapped onto a second line, and did not show the end of text added with the Paste button. The field now keeps the keyboard until you dismiss it, shows the whole draft up to four lines, and scrolls to the caret beyond that.

- Show how much memory a tab's processes really hold. On macOS the tab hover card's process list and its total now show each process's memory footprint, the figure Activity Monitor shows, which counts memory the system has compressed or swapped out. They used to show only the part currently in RAM, which under memory pressure can be about a tenth of the real figure (measured: 27 agent tabs held 40.6 GB, of which 36.7 GB was compressed or swapped). The `tab_status` MCP tool adds `footprint_bytes` beside `rss_bytes` for each process.

- Stop Chau7 (Next) from starting two `aethyme` processes every 30 seconds for each open repository whose Aethyme broker has had no activity. Before polling, Chau7 now checks whether the repository's broker database has changed, without starting a process. If the database has not been written for over five minutes, no PR watch is due and the last check found nothing, it skips the round, with one real check at least every five minutes. Repositories with broker activity are still checked every 30 seconds, so new deliveries arrive as quickly as before.

- Fix Codex notifications and tab highlights going missing. Codex's hook names the shell it ran in, not the tab, so Chau7 took its events for another Chau7's and dropped them; they are now routed to the tab that owns that shell. Codex's newer questions (`request_user_input_async`) are now detected and stay pending until answered. A persistent "waiting" tab style is now cleared when the session starts working again (a new prompt or turn, tool activity after a wait for the next message, or an answered Codex question) instead of staying until the app restarts.

- Fix new tabs failing with "could not start shell" once about 35 tabs were open. Each tab holds four terminal handles and Chau7 kept the macOS default of 256 open files; it now raises its own limit at startup. Shells started by Chau7 inherit the higher limit (`ulimit -n`).

- Cap terminal refresh by how busy the computer is: 120 Hz normally, 60 Hz above 50% CPU and 30 Hz above 90%, with typed input still shown immediately. Background tabs refresh at 30 Hz. The fixed caps remain available in Settings.

- Repaint unchanged terminal rows from their recorded text instead of glyph by glyph, cutting terminal paint time by about half when only part of the screen changes.

- Add a scrolling-output mode (`--scroll-lines`) to the performance lab's terminal workload.

- Give each iPhone its own relay credential, so removing a phone on the Mac now cuts it off at the relay as well: the Mac tells the relay which phones it trusts (the relay keeps a short hash of each phone's key until the Mac replaces the list), a removed phone is disconnected and refused, and after the first removal the credential all phones used to share stops working for that Mac. The pairing QR carries a credential that only works until the code expires. Needs the updated relay; with an older relay everything behaves as before. A phone still on an older app must update and scan a new QR once a phone has been removed.

- Make the relay's protection against a slow phone work: the iPhone now reports how much terminal data it has taken in, and the relay drops replaceable full-screen frames, then disconnects, for a phone that is megabytes behind. Before, the relay measured a value its platform never provides, so the protection never engaged.

- Remove the six-digit pairing code from the Mac's Remote settings; pairing is by scanning the QR code.

- Let commands sent from the iPhone get past the Mac's dangerous-command guard: a held command now appears on the phone as an approval, approving it runs it and denying it drops it, instead of the phone being refused until someone answered on the Mac. Commands on the block list are refused with the reason, and no longer leave a notice that swallowed the phone's next input.

- Stop the Remote settings from showing a pairing code that has expired or belongs to a stopped helper: an expired code is replaced by a notice until the new one arrives. The pairing instructions now describe scanning the QR code, how long a code lasts and that it works once, and the Copy Device Details button is gone.

- Restart the Remote Control helper when it stops on its own, waiting 1 second and then twice as long each time up to a minute, and show in the Remote settings whether it is running, starting, restarting (with a countdown) or stopped, and how it last ended.

- Stop Remote Control from starting, or showing a pairing QR code, while the relay URL is empty or still the example placeholder; the Remote settings now say to set your own relay URL first.

- Show a command the Mac refused or held as a message on the iPhone instead of putting the connection into an error state.

- Bind iPhone pairing to the QR code: the phone now proves it scanned the QR instead of sending the six-digit code through the relay, so nothing the relay sees can be used to pair another device. Pairing a new phone needs the updated iPhone app; phones already paired are unaffected, and the updated iPhone app can still pair with an older Mac. The cached tab list is now always encrypted.

- Make the iPhone app quicker to use and pairing honest: Send is a tap by default (hold-to-send is a setting), the launch splash leaves as soon as the first screen is ready, and full-screen programs no longer repaint for output that changes nothing visible. Pairing is by QR code only and reports success once the Mac accepts; a refused or unanswered code no longer replaces a working pairing. Disconnect now holds until you tap Connect, Settings gains Forget this Mac, and re-pairing after the Mac forgot the phone no longer waits three seconds.

- Fix the iPhone terminal: it no longer stays in the plain-text view after reconnecting, it keeps the newest output and the cursor on screen when wide lines are folded to the phone's width, and it keeps blank lines between folded lines. The app may now draw at up to 120 Hz on ProMotion displays.

- Make terminal text reach the iPhone sooner and with far less data: the Mac sends the first output after a pause immediately, stops sending full-screen grids the phone does not use or already has, tells the phone the terminal size and when a full-screen program is running, and answers the phone's request to resend a tab.

- Fix pairing a second iPhone, or re-pairing with a new key, which timed out while another phone had been connected. A pairing code now stops working once it has paired a phone.

- Keep terminal output and input flowing to the iPhone while the relay is slow to answer notification and approval requests; deliver input rejections and terminal size to the phone; stop large pastes and oversized frames from dropping the relay connection.

- Make the performance lab's synthetic input reach the app by sending it to a tab the lab created.

- Let the performance comparison gate target the time terminal output waits before processing, measured over the whole trial phase.

- Build the Go services with Go 1.27.4, which fixes the net/http advisory GO-2026-6859.

- Include the age of buffered terminal output in performance snapshots, while holding its buffer lock for less time.

- Add bounded diagnostic timing from terminal input to the next visible output paint.

- Keep the optimizer wrapper bypass test compatible with multicall utilities on Linux runners.

- Remove the retired standalone Swift MCP bridge and its legacy-only checks; the Rust app continues to use its own bridge.

- Keep passive diagnostics compatible with the Rust profile-isolation guard while continuing to reject Swift-profile paths and unrelated readers.

- Prevent unhandled forwarded shortcuts from looping and making the app unresponsive.
- Resolve terminal font candidates directly without enumerating the installed catalogue, retry newly installed font families after a miss, and retain diagnostic evidence on cancellation while reaping unresponsive bridge helpers.

- Cache macOS font families with font-registry invalidation and keep terminal layout from waiting on the PTY writer lock. Avoid copying scrollback rows just to detect blank autosave padding.
- Add passive local performance capture for the running app, including native counters, launch-matched hang samples, caller-specific font timings and build-verified symbolication. Failed diagnostic handshakes now clean up their bridge process.

- Add an opt-in cloud production-candidate build with a source receipt for guarded local installation, so a busy Mac can avoid native compilation without publishing a release.

- Restore Mac-to-iPhone QR pairing in Remote settings with complete v3 relay credentials, local background encoding, cached rendering and expiry handling. Keep admission credentials out of diagnostic and clipboard serialization, and preserve an opaque white quiet zone for scanning.

- Keep Markdown source navigation and selection in the native editor, including arrow keys and their modifiers, while retaining application shortcuts, F11, Control-Command combinations and Control-Tab.
- Preserve unsaved editor buffers when opening files, require confirmation for cleared files, reject stale Open/Save As/Reload dialogs and reads, retain the caret on explicit reload, and apply line jumps immediately to the visible editor. Keep cursor selection and Markdown counters current after external reloads.
- Indent and outdent all selected Markdown lines without deleting their text; keep Unicode selection and native undo intact.
- Serialize and coalesce editor saves off the UI thread, retain newer unsaved edits, propagate queued save failures, and fence saves and file-watch reads to their captured disk revision. Save through exclusively owned temporary files, retaining existing file permissions and symlink targets without overwriting an unrelated staging file.

- Keep repository and recording persistence drains and log flushing off the UI quit callback; retain a repository durability barrier before marking shutdown clean.
- Retain a UUID-bound Rust function/address map outside fast macOS bundles before stripping and signing their installed executables, so production hang stacks can be mapped without shipping debug data.

- Skip unchanged autosave exports before walking or hashing terminal history. Track terminal mutations and retained-history changes, keep session metadata fresh, and retry captures after failed persistence without retaining a second history copy.

- Stop tab-bar scrolling at the final tab control. Clamp later-tab reveals and in-flight animations to the natural content end, keeping the first viewport anchored without allowing an empty scrolled tab bar.

- Keep all fitting tabs visible with no artificial trailing scroll space. Anchor selections from the first viewport at the start; align later tabs to the left only when the strip overflows, and reset stale scrolling when tabs fit again without rewriting a settled offset.

- Reduce autosave lag by matching startup-tip artifacts at their measured border width, skipping ineligible interior boxes, and reusing unchanged scrollback captures without another retained history copy. Measure the complete UI capture and normalization separately from background writes, while preserving write retries and fresh session metadata.

- Align the selected tab to the left edge of the tab bar when switching tabs, using fresh fixed-viewport measurements and enough scroll room for the last tab. Keep manual scrolling responsive and hidden tab bars idle.

- Skip scrollback maintenance jobs for already-archived background sessions and protected TUI tiers; park the retention worker until work or explicit shutdown arrives, while retaining history after an alternate-screen TUI exits.
- Park idle PTY readers until output, disconnection or explicit input/focus/shutdown signals arrive, removing their one-second timeout wakeups without changing terminal output pacing.

- Add a shared authenticated loopback HTTP MCP endpoint for Codex and Claude Code, avoiding per-client bridge processes while preserving permission and subscription isolation. Other clients retain the stdio bridge. Closing or replacing an event stream releases its connection promptly, including stalled clients; closed sessions immediately release backend sockets and capacity.

- Replace MCP bridge liveness polling with OS process and pipe events, removing periodic idle wakeups while preserving prompt client cleanup.

- Keep nested Codex notify hooks from replacing a live tab’s conversation identity. Bind reported threads to the primary native CLI process from the existing process snapshot, preserving foreground session changes and resumable parent conversations.

- Keep unverified and subagent Codex notify reports from replacing a tab’s resumable foreground identity, even when the report comes from the same native CLI process. Verify exact first-line session metadata off the UI thread.

- Explain unavailable saved conversations in their restored terminal and MCP status instead of silently omitting the resume command. Keep recovery identities inert even when live ownership changes after preparation, and distinguish missing history, missing conversation IDs and conversations already open in another pane. Before a production update asks to quit, verify active native Codex IDs against their exact local history metadata and retain a private audit; existing archived recovery IDs stay inactive.

- Process proxy streaming usage and token-rate events incrementally, avoiding a full response copy and repeated SSE line copies while preserving forwarding and accounting.

- Park transcript token-rate monitoring when no AI run exists, and wake it on run admission, identity changes and exit while retaining active CLI polling and historical readings.

- Reduce terminal lag: reuse the prepared paint of unchanged terminal rows, and stop copying hidden tabs' grids on every output batch. With 13 busy AI-style tabs, CPU per output batch fell about 3.8 times. The performance snapshot now ranks slow stages against per-stage time budgets, counts window frames, and separates main-thread congestion from deliberate frame pacing.
- Deliver a runtime agent's first prompt only once the agent is really running: a launch typed into a new tab is no longer marked finished by the shell's first prompt, an agent session counts as ready only when its own process runs in the tab (never at a shell prompt), and input the command guard holds is logged and reported to MCP and runtime callers with the reason, including in tab status.
- Keep every AI tab resumable: a Claude Code or Codex hook that reports its session from inside a tab now binds that provider and session to the tab, even when the tab was saved under a different or stale provider, instead of being refused and leaving restore with no resume command. Events routed to a tab by its directory never bind a session.
- Watch the macOS proxy parent with a native process-exit event instead of permanent polling, preserving reparenting detection and a portable fallback.

- Park hidden terminal cursor timers until visibility, hover prewarming or settings changes require them; keep visible blink and suspension deadlines live.

- Share one one-second housekeeping timer across terminal sessions, retaining sessions weakly and parking it after the last session closes.
- Limit process argument reads to subscribed terminal process trees while keeping native child detection and SSH/provider resolution live.

- Keep hidden terminal output from invalidating the native window while preserving live output processing, tab reveals and hover previews.

- Avoid whole-workspace redraws for repeated hidden-tab output while preserving activity timestamps, idle-tab revival and visible age panels.

- Reduce remote idle refreshes from every 150 ms to once per second while retaining agent supervision and output deadlines. Poll terminal grids at 150 ms for a ready phone or active viewer, skip output batching without a consumer, and apply remote settings only when they change.

- Remove the remote IPC listener's idle 50 ms accept polling. Wait for incoming connections or an explicit shutdown signal while preserving client replacement, frame delivery and socket ownership.
- Wake remote control on settings, IPC and grid-completion events; park it when disabled and schedule live metadata, output batching and agent supervision at their actual deadlines, without adding timer callbacks to immediately flushed output.
- Wake MCP subscriptions on actual journal changes or their heartbeat deadline instead of polling every 100 ms; coalesce wake tokens while preserving ordered replay and immediate cancellation.
- Let file tailers sleep until their actual poll deadline and wake them immediately on shutdown.
- Stop idle Metal display callbacks and static-terminal redraws, and replace the proxy task grace-period scan with a deadline timer.
- Add an isolated macOS performance lab with verified terminal workloads and separate app, MCP bridge and proxy CPU, physical-memory and wakeup measurements.

- Show tokens per second for resumed Codex tabs: Codex keeps writing a resumed session to the file of the day it was created, which Chau7 now finds through the path Codex records instead of only today's and yesterday's folders.
- Install Chau7's session-only Codex and Claude Code hooks by default so plain `codex`/`claude` launches record their session in their tab and restore offers a resume prompt again. An explicit uninstall in Settings is remembered; modified helpers are left alone. Settings now reports them as installed for Chau7 sessions.
- Prefill saved resume commands in every restored command tab after its shell reaches a prompt, including background tabs, without submitting them.
- Patch the app's Rust TLS dependencies to Rustls 0.23.46 and WebPKI
  0.103.16 for the current TLS and certificate-validation advisories.
- Update the coordinated GPUI kit to 0.8.0, SVG test renderer, compatible Rust
  lockfile dependencies, Python test tooling and GitHub Actions. Keep CI's
  Swift formatter on the repository-pinned release for reproducible checks.
- Update the Cloudflare development toolchain and pin its local runtime's HTTP
  client to the patched Undici 7.30.1 release in both Worker services; update
  the relay test plugin's Zod to 4.6.6 to bound collection validation memory.
- Stop memory-pressure cache eviction when macOS reports recovery, and stop
  critical shedding when pressure drops to a warning, while preserving
  independent protection against Chau7's own high memory use.
- Refresh cached Claude session metadata on Windows when a history file is
  replaced, even if its size and timestamps stay the same.
- Close the MCP bridge as soon as the AI tool that started it stops reading or exits, instead of leaving it connected to Chau7.
- Restore the macOS fullscreen fixes that never reached main: no empty titlebar row above the tabs, tabs stay clear of the revealed menu bar, and borderless windows no longer crash in fullscreen.
- Warn about denied Full Disk Access once instead of on every check.
- Label library log lines by source and stop logging the expected window-close race as an error.
- Stop reporting command start-up and shell loading time as input latency.
- Hang up shells when a tab closes or the app quits, so they save history and run exit hooks instead of being killed.
- Ignore AI notifications addressed to another running Chau7 app's tabs, so running two Chau7 apps no longer shows duplicate alerts.
- The iOS app checks pairing fields in one pass and warns when an issue report is too long or the service cannot confirm its creation.

- The iOS pairing scanner now explains how to restore camera access or retry a scan when the camera is unavailable.

- On iOS, sending an issue locks the submit button immediately. Changing Macs clears the previous approval history. Diagnostics writes and clears now run in order.

- iOS and Mac Remote now defer new Live Activities until the app is active, distinguish background launches from interrupted sessions, accept pending-state telemetry, and measure terminal output transit for compatible phones. The Mac helper checks idle relay connections and separates routine session messages from warnings.
- iOS: keep the diagnostics log out of device backups, clear old diagnostic exports before each new one, stop pre-filling the pairing secret in the Re-pair sheet, reject pairing codes whose expiry cannot be read, and always stop the camera when the QR scanner closes.
- iOS: the Live Activity's Approve and Deny buttons are replaced by Review, which opens the approval in the app instead of answering it from a link.
- iOS: update a stale Live Activity in place instead of adding a duplicate, and end it on Disconnect or when the pairing changes.
- iOS: a notification tap on a cold launch now opens the Approvals tab on the matching card.
- iOS: a silent push no longer freezes the terminal on screen, a rejected pairing stops retrying and keeps its Re-pair prompt, and a locked Keychain at launch no longer leaves the app unpaired.
- iOS: stop re-copying the full terminal text buffer on every frame and the full diagnostics log on every entry once they are full, and free each tab's replay buffer once its terminal is built.
- Answer read-only MCP tab queries within one second when the interface is busy, instead of blocking the client.
- Bound the number of tracked Claude Code sessions.
- Bound the proxy IPC line buffer and drop over-long lines.
- Refuse to take over or delete a remote IPC socket that another running instance owns.
- Keep draining proxy and remote agent output after invalid UTF-8, so the helpers never block on a full pipe.
- Follow AI hook and event logs with the shared tailer, so split multi-byte characters and rotated logs are read correctly.
- Reap the curl helper even when a bug report body cannot be written.
- Keep the dangerous command confirmation inside the window for long pastes, with a scrolling command preview.
- iOS: offer Re-pair only when the pairing is stale, rejected, or the Mac
  identity changed, keep Retry inline for transient failures, and show the full
  connection error without expanding the banner.
- Draw emoji written with a variation selector, such as `⚠️`, two columns wide
  so Claude Code and Codex output no longer shows or copies an extra space
  after them (#213).
- Remove the legacy SwiftUI/AppKit macOS app from the repository; the Rust/GPUI
  app in `apps/chau7-next` is the macOS app, and `v*` tag releases now sign,
  notarize and publish its production build as `Chau7-AppleSilicon.dmg`/`.zip`.
  The shared Rust crates moved to `crates/`, the analytics proxy to
  `services/chau7-proxy`, and the iOS app's `Chau7Core` Swift package to
  `apps/chau7-ios/Chau7Core`. The Swift app remains in git history and prior
  release tags.

- Coalesce toolbar sizing after window resize bursts and skip unchanged AppKit
  constraint updates.

- Defer the Rust app's final restore capture until the active window update has
  unwound, and keep the app running when a complete snapshot cannot be queued.
- Snapshot and compare restore state around production updates, retain unresolved
  restore-loss incidents, and add an offline recovery helper for preserved tabs.

- Record screen safe areas in isolated fullscreen checks and distinguish forced
  menu visibility from pointer-driven reveal, with explicit focus validation.

- Refresh isolated restoration fixtures through the production scroll action
  before checking cached styled history and print snapshots.

- Preserve custom titlebar transparency in macOS fullscreen transitions so
  revealing the system menu does not introduce an opaque native titlebar.
- Add a guarded repeat update for existing Rust production installations, with
  candidate verification, saved-state backups and retained rollback bundles.
- Compile the repository history-search test helper only on its supported Unix
  test targets, fixing the Windows warnings-as-errors check.

- Focus and select the full tab title when opening Rename Tab or moving from
  the color row to its name field, including with a native editor open; clicking
  the title keeps keyboard input there.

- Keep tab reordering in its source window when another window overlaps it;
  resolve transfers against the visible frontmost window and native screen
  coordinates, including multiple displays. Recognize vertical drags and keep
  menu destinations stable when another window closes; cancel unavailable
  destinations before removing any source tab.

- Return keyboard focus from the native Markdown side panel to the terminal
  when clicking another pane, including after the editor surface remounts.
- Paste terminal selections into the Rust Markdown side panel as exact plain
  text, preserving line breaks and indentation without injected Markdown
  wrappers or boundary whitespace. Keep rich clipboard flavors available to
  other consumers and continue rendering existing styled Markdown blocks.
- Collapse native editor fragments that contain only hidden terminal metadata,
  including fragments containing just the wrapper line terminator.
- Continue drag selection beyond terminal edges, retain the pointer column,
  stop on release or focus loss, and accumulate scrolling TUI content without
  including fixed headers or input footers. Preserve both endpoint characters
  when a selection reverses direction.

- Anchor Rust tab status outlines to the same bounds as their rounded backgrounds,
  correcting the padding offset; align repository brackets and tab measurements too.

- Group Rust idle tabs by repository with colored headings, section separators,
  full-path tooltips, and a scrollable list above Close All Idle.
- Add an opt-in Rust setting for numbered shortcuts to select only tabs in the
  tab bar, preserving the existing all-tabs behavior by default.

- Forward requested wheel events to full-screen terminal apps such as Codex,
  even when click/drag reporting is off. Honor DEC 1007 alternate scrolling,
  keep Shift/Ctrl and active text selection local, and expose numeric input
  modes in performance snapshots.

- Preserve fractional trackpad movement when scrolling terminal history.
- Keep terminal drag selection active outside pane bounds, extend word/line
  selections after double/triple click, and select the correct history rows
  while scrolling. Preserve Option-drag copy suppression through mouse release.

- Restore continuous repository group lines and pale repository-colored tab
  backgrounds, and align waiting/status outlines with the tab's rounded edge.
- Preserve focus in repository-panel inputs and restore terminal input focus
  when switching panes; render split separators as one thin visual rule.
- Keep terminal engine diagnostics opt-in during normal use while retaining
  numeric performance measurements and warning/error logs.
- Report the canonical Rust build channel and source revision in diagnostics.
- Account for failed telemetry worker jobs and disconnected queues without
  reporting an unavailable worker as healthy or leaving stale pending writes.

- Preserve Swift synthetic AI tracking metadata and legacy command-block/preview
  payloads as inert Rust restoration data through activation and later saves.
- Distinguish preserved metadata from actual migration loss warnings, and keep
  validated CLI resume commands separate from archived source commands.
- Add a guarded local Rust upgrade script with verified backups, reusable build
  receipts, explicit failure/success stages, and manual application launch.

- Keep terminal folding compatible with strict Rust 1.99 Clippy checks.

- Preserve iOS command drafts until WebSocket completion and retain uncertain
  sends for an acknowledged manual retry; fence callbacks and pending-state
  fetches across reconnects and pairing changes.
- Clear approvals, queued decisions, drafts and telemetry when changing paired
  Macs, and release in-flight approval state for same-host reconnects.
- Preserve split UTF-8 characters and a bounded text fallback on iOS; map the
  cursor and wide graphemes correctly when folding the Rust terminal grid.
- Validate and confirm Swift SSH URL actions, keep queued input on the new tab,
  and honor explicit SSH ports in both macOS apps.
- Require shared tab identity before recovering legacy secondary windows from
  a backup, preventing unrelated windows from being restored.
- Bind asynchronous Git changes to their command UUID and completion order;
  discard delayed diff requests after switching tabs so they cannot steal focus.
- Target remote MCP approval context at the requested tab and evict discarded
  protected inputs together with their pending approval cards.
- Honor Xcode's selected simulator architectures in the iOS Rust build and
  recheck nested Rust sources through Cargo on every build invocation.
- Prevent CTO wrappers from recursively resolving themselves when HOME changes
  or PATH contains symlink aliases; honor CARGO_HOME in the iOS Rust build.
- Keep home-derived stores isolated in XCTest even when a test clears its
  explicit override, and make test fixtures respect isolated homes and services.

- Preserve user directory names when localizing Full Disk Access alerts,
  using translated string slices for native prompt buttons.

- Use the compiled app identity in production menus, windows, permission guidance,
  notification warnings and localized resources while retaining Next beta labels.

- Verify remote host labels and notification warnings against the compiled beta
  or production app identity under strict Clippy checks.

- Keep the Swift restore converter clean under strict Rust 1.99 Clippy checks.

- Decode Swift restoration identifier and preview fields using their exact
  persisted JSON names, and isolate URL handling by production or Next channel.

- Refuse packaging into Applications, app-bundle symlinks, external existing
  apps, or generated bundles with open files before invoking the compiler.

- Keep the beta packaging receipt valid when the Cargo feature list is empty
  under the system Bash shipped with macOS.

- Convert Swift restore bundles and UserDefaults indexes without modifying the
  source, retaining valid AI resume directories and dashboard repository roots.

- Add a separately gated Rust production candidate workflow, explicit release
  version metadata, and artifact reuse for Developer ID signing and notarization.

- Add explicit, read-only Swift and Next restore imports with dry-run counts,
  source-integrity checks, instance locking and atomic complete-bundle publication.

- Prepare an explicit Rust production build channel with the stable app identity
  and versioned writable storage, preserving Swift and Next data for rollback.

- Start terminal windows immediately and show a splash only when no terminal
  frame is painted after 200 ms. Dismiss it on the first terminal paint, suppress
  late splash frames, and decode the logo before opening its window.

- Preserve restore data when quitting during startup and expose numeric launch
  milestones, including first terminal paint and prompt readiness.

- Persist telemetry extraction provenance without overwriting live metadata,
  and resolve Claude transcripts in project paths with spaces or punctuation.
- Separate terminal input dispatch from CLI response time, measure output through
  CPU paint completion, and prevent hidden output from inflating render latency.
- Reduce empty PTY parser polling while retaining immediate output and shutdown
  wakeups, and report PTY queue/send-call and autosave capture costs numerically.
- Correlate AI telemetry with its owning tab and provider session, reject stale
  or ambiguous folder matches, retain explicit fallback provenance, and retry
  owned Claude start identities with bounded process-detection retries.
- Refresh AppKit Workspace state between isolated native focus observations so
  companion-to-fullscreen activation checks do not poll a stale foreground PID.
- Anchor native fullscreen traffic lights in a small top-left host so AppKit
  titlebar layout cannot move them to the bottom after resizing or focus loss.
- Measure native control placement in screen coordinates and allow bounded
  LaunchServices activation time through actual fullscreen Space transitions.
- Borrow retained AppKit application handles in native focus timeout diagnostics.
- Switch between two uniquely owned native fixture apps when checking inactive
  fullscreen controls, and retain bounded focus diagnostics on timeout.
- Preserve live cursor columns and meaningful blank cursor rows during restore,
  and verify fullscreen reactivation through a separate owned LaunchServices stage.
- Match native prompt markers after terminal row padding is stripped by text export.
- Trim saved terminal viewport padding before replay, remove exact legacy startup
  tip duplicates, and keep the live prompt after useful content across resizing.
- Bound retries for transient Linux ETXTBSY failures when spawning isolated CTO
  test wrappers and give each test fixture a unique temporary directory.
- Reposition native fullscreen controls on focus loss as well as focus regain;
  assert their top-edge placement and visible pixels across real app deactivation
  and reactivation in the isolated fullscreen fixture.
- Exercise the real main-thread AppKit green button to leave fullscreen in isolated acceptance,
  and let SSH and text indicators shrink inside crowded tab chips.
- Keep the new OpenCode logo inside the Rust app assets to avoid rebuilding the
  Swift app when its icon changes, and finish native fullscreen observer cleanup.
- Guard fullscreen control installation against missing content views and use
  the pinned objc2 retained-object APIs.
- Keep real AppKit traffic lights visible in Next fullscreen content and restore
  their native titlebar placement on exit; exercise an actual fullscreen Space
  and capture native control composition in isolated acceptance.
- Show the OpenCode logo on Next tabs and validate canonical OpenCode resume
  commands, including once-only restoration prefill through owned fake shells.
- Detect live SSH descendants and show a host badge alongside the active tool
  logo, clearing it when the SSH process exits and excluding query-only modes.

- Match Settings and secondary-window titlebars to their content palette,
  including title text and separators in light, dark and high-contrast modes.
- Keep package installation and unrelated runner argument paths from being
  mistaken for live AI tools while retaining supported launcher detection.
- Reuse production window options in Next native restore and keyboard fixtures
  so zoom and fullscreen control checks exercise the real custom titlebar.
- Initialize the production terminal command guard in the isolated tab-zoom regression.
- Delay Next shell loading indicators until 500 ms and avoid animation redraws
  while the indicator is hidden.
- Keep Next native window controls in their parent coordinate space after zoom
  and retain custom titlebar controls in fullscreen presentation policy.
- Preserve terminal top and side padding while removing the explicit bottom inset.
- Detect OpenCode commands, live processes and supported package runners; compare
  the Rust tool names and aliases with the current Swift registry in regression tests.
- Avoid interpreting ordinary file arguments as running AI tools.
- Preserve each Next tab's zoom when unrelated settings change, repaint updated
  appearance, and use the same 8 pt minimum for default and interactive zoom.

- Initialize the native editor layout system before editing so the line-number ruler cannot clear marked composition during its first repaint.
- Capture bounded native AppKit call stacks when styled storage edits overlap marked text in the isolated editor acceptance fixture.
- Await the production cached scrollback grid before native print
  acceptance, retaining exact ANSI color checks and pixel diagnostics.
- Start the production repository registry in isolated native Restore
  acceptance and drain its writes before removing the fixture profile.
- Validate restored split metadata through real branch changes in owned
  synthetic repositories and report each grouping predicate on failure.
- Trace attribute-only AppKit text-storage edits during the isolated native
  composition fixture with a bounded call stack, preserving the strict
  marked-text survival assertion.
- Regroup both the old and new automatic repository groups when a middle tab
  changes its primary repository or leaves it, preserving selection by tab identity.
- Keep native print snapshot validation compatible with strict Rust 1.99 checks.
- Print the Next terminal through its shared CPU grid painter, preserving ANSI
  colors, graphemes, images and overlays in an owned PNG without replacing the
  displayed frame cache.
- Keep Next automatic repository groups attached to the first terminal in a
  split, use the displayed terminal for manual grouping, and expose those roles
  in read-only MCP diagnostics.
- Restore explicit tab-bar refresh commands, retire native Services and image
  drop registrations when windows close, and anchor the status popover to its
  menu-bar button.
- Resolve isolated Keychain service names once when replacing credentials.
- Ship an opt-in CLI installer that works directly from the Next app bundle
  without a source checkout or Rust toolchain.

- Skip Next cursor-blink redraws for unfocused terminal views that already
  paint a solid cursor, and show the cursor immediately when focus returns.

- Show Analytics generation-rate measurement times and identify retained older
  readings so historical throughput is not presented as a live measurement.

- Open Next diagnostic files and folders through the native path API, preserving
  spaces, Unicode and URL-reserved characters in profile paths.
- Refresh the verified Next test-package download and document grouping settings,
  performance access and the remaining physical acceptance checks.

- Capture native LaunchServices fixture output in its private local bundle root
  before archiving verified retired runs, avoiding external-volume spawn failures.

- Accept every production language in the native Settings fixture, including
  Hebrew, and check each language against Swift search metadata.

- Validate native build-only mode before fixture locale selectors so invalid
  build invocations report their mode error consistently.

- Coordinate the owned native fixture's first ordered-front reveal through an
  exact bundle/PID LaunchServices acknowledgement within its existing five-second
  deadline; require both activation stages while retaining strict frame and focus checks.
- Reuse a verified native fixture build across acceptance cases and retain
  validation evidence in a caller-selected directory.
- Document persistence and retention of captured token-rate performance readings.

- Show localized rendering suspension status in Next hover cards, preserving
  the status before preview prewarming and hiding it for reactivated tabs.
- Match Unix helper shutdown with SIGTERM, SIGINT and final owned-child kill,
  keeping remote reaping off the UI thread.
- Export existing bounded per-tab generation-speed readings through performance
  JSON and MCP with measurement source/timestamp and explicit missing values.
- Synchronize the Swift atomic-file-write test with its monitor's startup queue
  to remove a readiness race without extending its five-second deadline.

- Fix the AppKit window type import for fixture-only editor diagnostics.
- Request explicit foreground activation for the owned native Restore fixture and add bounded editor focus/window diagnostics; preserve strict native acceptance assertions.
- Activate the owned AppKit accessibility adapter before native Restore frame measurements.

- Strengthen native Restore acceptance to measure post-reopen frames and require final app/key-window focus; keep existing deadlines.

### Build

- Diagnostic Next builds bypass CTO output filtering so the full Cargo log
  streams directly. Fast builds retain their existing output and profile.
- Preserve Python MCP request stage, child status and bounded stderr on a
  response timeout; upload quality logs on CI failure without changing deadlines.
- Use modern AppKit activation and an exact owned-app handshake in the native
  restore fixture, retaining strict focus, visibility and rendered-frame checks.
- Corrected native accessibility fixture reads to use GPUI's direct entity
  update return values. Native action and dashboard assertions are unchanged.
- Locate the unique styled scrollback marker in the retained-history viewport
  without assuming row zero; preserve exact cell and grapheme replay checks.
- Refreshed compatible Rust lockfile resolutions, including `proptest` 1.12.0,
  `sha2` 0.11.1, `schemars` 1.2.3 and `smallvec` 1.16.3. Retained the exact
  upstream GPUI constraints on `cocoa`, `generic-array` and
  `unicode-properties`.
- Added cell-level ANSI replay and native retention checks for styled
  scrollback, combining accents, CJK wide cells and VS16 emoji. The native
  check covers in-process reload; application restart remains a separate check.
- Corrected Chau7 Next diagnostic packaging to use Apple `dsymutil -o`, after
  a real Xcode attempt on `37c51cc3` rejected `--out-file`. The source contracts
  passed, including an executable fake that requires exit 2 and the expected
  error for that rejected option, absent DWARF and UUID mismatch. Diagnostic
  symbols remain beside the signed bundle; fast packaging performs no symbol
  work. Real-tool integration evidence is recorded separately in PR #229.
  Application Rust/Go source is unchanged.
- Application checkpoint `4d8f55b1` passed all 21 isolated native cases, the
  separate keyboard fixture, 3,023 Rust tests (two ignored), nine compiler
  stages, ten separate quality gates and all six reported CI checks. These
  passes do not establish a fix for the previous intermittent IME failure;
  physical input-method and remaining Mac checklist acceptance stay open.

### Fixed

- Borrow blank and grapheme-cluster terminal text during painting to avoid
  temporary allocations while preserving exact UTF-8 bytes and styling.
- Expose bitmap and glyph cache reclaim wall time, cached bytes and entry counts
  through the existing performance work profile. Cached bytes are not RSS freed.
- Avoid restarting Next settings scroll animations for subpixel layout adjustments;
  preserve the existing deadline and apply the exact final offset on a real frame.
- Exposed the repository-group dashboard action as an accessible button in Next.
  Native fixtures press the actual macOS control and verify the exact group
  dashboard after a newer rendered frame.
- Added an accessibility Click action to tab radio buttons, using the same selection and
  focus path as the existing tab UI.
  Native regression fixtures also check the advertised press action and the selected
  values exported by macOS.
- Scoped Chau7 Next's Services selection to the focused terminal and window,
  refreshed it when selection changes, and cleared it when terminal input or
  Clear Screen resets the selection. Swift does not advertise an NSServices
  requestor.
- Chau7 Next streamed token-rate details use the same provider display names
  and optional model suffix as Swift, including Unknown and future providers.
  Added pure mapping and IPC parser regression coverage.
- Pre-commit review checks fresh live Codex state before sending or submitting
  review input, rejecting stale terminal banners after the agent exits.
- Deferred MCP terminal queries exclude saved layouts containing only editors;
  unavailable PTY logs return empty snapshots as in current Swift.

- Read-only MCP status and buffer queries now recognize restored tabs whose
  terminal panes remain deferred. These queries report unavailable terminal
  state without activating the pane; mutations still require a live session
  and explicit MCP control.

### Validation

- Published source `e0cd62d9761e1d76580adb47aa92f6b2c7c78300` passed five
  selected commit gates, five selected publication gates and a separate
  ten-gate exact-head full-quality run (136.210 seconds, source clean before
  and after). Its optional fixture-feature IME-diagnostic build failed with
  E0277 at `native_markdown/fixture.rs:433`, where `?` was applied to a
  `FixtureStorageObserver`. The build stopped before app launch, so no native
  diagnostic result exists for e0cd62d. This is retained as a historical
  pre-launch failure: on `4d8f55b1`, the corrected fixture compiled with
  Cargo exit 0 and its focused diagnostic case passed. The original binary-only
  DWARF failure remains preserved. The separate fast sequence passed all nine
  compiler stages and all 21 isolated native cases. The later trace does not establish a cause or
  production fix for the earlier composition failure. At the contemporaneous
  PR read 1970, three parity checks had passed while the OS matrix and Quality
  were still running.
- Checkpoint `c8ede4d4662a3b38a25bfe6f4885978769454ab1` passed all nine
  fast compiler/package stages, ten separate full-quality gates and 3,023
  Rust tests (two ignored). The normal build took 50.614 seconds with a warm
  cache. Software native acceptance passed 4/4; Auto with unavailable Metal
  passed Restore, Settings and Cache but failed Editor composition (3/4).
  The sequence stopped before locale and accessibility cases. The separate
  keyboard fixture passed. No cause or production fix is established for the
  composition loss between frame callbacks. All eight matrix apps retired.
- On that same checkpoint, two-process deferred-tab MCP acceptance passed:
  known parked terminals returned blocked read-only readiness and empty buffer
  and PTY-log snapshots, without starting the target shell or granting control.
  Saved tab/pane identity and styled scrollback persisted through two graceful
  quits. Live emulator replay remains unverified. The normal package passed
  exact 68-byte MCP input, active-child graceful quit, numeric validation of
  1,868 values and 16 persisted performance rows, and all five synthetic
  RunData checks. All owned test apps retired; no provider or device was contacted.

- Source `7c7a3e0c9f78d0272f85c2c1ae8fb42edfc9938b` passed separate
  ten-gate full quality and 3,023 Rust workspace tests (two ignored). Normal
  and native-feature strict Clippy rejected two explicit early-return blocks
  in the deferred MCP read paths. Formatting and build/installer contracts
  passed; the sequence stopped before packaging or app launch. The follow-up
  uses equivalent Option propagation without warning suppressions. Fresh
  compiler and runtime validation remains pending.


- Exact source `baf03cb83fdc6925849e82e9345a4c443929339f` passed all nine
  compiler/package stages, separate ten-gate full quality, 3,019 workspace
  tests (two ignored), all 21 isolated native outcomes, and the separate
  keyboard fixture. Normal-package MCP input, numeric performance persistence,
  active-child graceful quit, and all five synthetic RunData stages passed.
  All seven PR checks passed. The normal optimized build took 39.319 seconds
  with a warm cache; no cold-build or speed-gain claim is made.
- An additional two-process normal-app test preserved its styled scrollback
  sidecar unchanged after both graceful shutdowns. It exposed a read-only MCP
  gap for existing deferred background tabs: lookup succeeded, but status and
  buffer output required a live terminal session and reported a missing tab.
  The follow-up recognizes those tabs without activating a shell or granting
  control. Status preserves blocked caller readiness; buffer output is empty
  until a terminal is attached, matching Swift. Fresh validation of this
  correction is pending. Saved sidecar persistence does not prove second-process
  live emulator replay. All owned test app processes have retired.
- Source `d8a04d4944a36556bf3346390b497d11814bf402` passed five staged
  commit gates, five publication gates, ten separate full-quality gates and
  the exact optional keyboard-case unit test. Its fast workspace tests, normal
  strict Clippy, formatting and build/installer contracts passed. Native-feature
  Clippy rejected one redundant closure in the fixture-only input-context trace,
  stopping the compiler sequence before any seal, package or app launch.
  The follow-up correction uses the associated function directly, preserving
  strict warnings; fresh compiler and runtime validation remains pending.

- Follow-up source `0f40436372eb13684a09e9449e35b24aad8ad2eb` passed seven
  staged commit gates, nine full-suite publication gates and four Python parser
  tests. Its focused optional Rust unit-test compilation failed on two keyboard
  fixture reads using `AsyncApp` where `App` is required; no app was launched or
  nine-stage compiler sequence started. The follow-up correction uses the
  existing `cx.update` path for both unchanged PTY-liveness assertions; its
  exact unit test passed on d8a04d49.
- On exact source `ab64761304b0339cdace38413bed241432e7e1a7`, all nine fast
  compiler stages passed and the workspace reported 3,019 passed tests (two
  ignored). The native Software matrix passed Restore, Settings and Cache; the
  Editor case observed marked composition disappear between repaint frames
  (3/4). The runner did not proceed to Auto, localized Settings or the optional
  accessibility case.
- GitHub workflow run `38313846802` reports macOS, Linux and Windows matrix
  success for this exact source. Artifact metadata identifies `11776452820` at
  29,556,237 bytes; it was not downloaded or locally verified. Quality run
  `38313846806` and the three parity checks also passed. All seven expected
  checks succeeded; the three cancelled jobs belong to the redundant matrix
  run stopped by shared concurrency.
- The separate signed normal package selected Software for its live windows,
  delivered an exact 68-byte MCP input to a third tab and preserved earlier
  tab input. The writer completed one accepted item with no failure or pending
  work; the performance snapshot showed zero failed frames and 16 active
  timers. An owned `/bin/cat` child was observed under the app before graceful
  quit; the app and child were gone afterward without forced signals.
- A separate isolated fake-CLI run persisted one completed assistant turn with
  exit status 0 and a unique marker. All five run-data stages, ten shutdown
  phases and read-only SQLite row/turn checks passed. It contacted no external
  provider or device. These checks do not close the physical Mac checklist.

### Diagnostics

- Optional native fixtures add bounded elapsed times, numeric AppKit event
  metadata, an exact text-storage edit observer and a capped first-observation
  stack. The observer unregisters on drop. These diagnostics capture no source
  text or key payload and change no acceptance assertion or production behavior.
  A separate diagnostic build is planned; an observation stack alone cannot
  identify the operation that cleared composition.

- The follow-up fixture-only code extends the earlier 64-event AppKit trace
  to a 96-event bound. It records input-context identities, native frame
  geometry and attachment decisions, marked-state around existing frame
  setters, and pending mirror/focus state around existing focus delivery. It
  captures no source text and changes no production behavior, acceptance
  assertions or deadlines. Compiler and runtime validation for this new source
  batch are pending.
- Earlier diagnostic: the fixture-only AppKit marked-composition trace added
  four `native-parity-fixture`-gated callbacks: NSTextInputClient insertion and
  marked-text updates, plus NSTextView single- and multi-range selection
  updates. It records fixed event names, ranges and booleans within its then-
  current 64-event cap; it captures no source text. Each callback invokes its
  exact superclass selector once with unchanged arguments. Existing acceptance
  assertions and deadlines are unchanged. The callbacks compile on ab647613;
  that Editor case observed marked composition disappear between repaint
  frames. The trace does not establish a production cause or fix.
- Add an explicit-only native `keyboard` fixture using the production keymap,
  app actions and native menus. Owned AppKit events exercise Cmd+C without
  selection, Ctrl+Tab and Cmd+D against local fake-shell PTYs; the assertions
  require the exact interruption byte, distinct split PTYs and new-leaf focus.
  The original four-case default matrix and deadlines remain unchanged. This
  fixture unit test passed on d8a04d49; native Clippy stopped the full sequence
  before runtime validation. It does not prove physical input.

### Maintenance

- Group Chau7 Next push and PR-to-default-branch CI runs by their shared head
  repository/branch and target base, preserving distinct fork, other-base and
  manual runs. Add a context-model contract; actual CI behavior still requires
  validation on the new revision.
- Upgrade the Issues Worker to Wrangler 4.149.0 and Prettier 3.9.10 with the
  corresponding locked runtime/tool cohort, completing the captured npm
  direct-version delta. Its existing Sharp 0.35.5 override remains current.

- Cover the Chau7 Next Cargo workspace with weekly Dependabot updates,
  grouping coordinated GPUI version and security updates for review. Document
  the manifest/vendor/provenance/lockfile coordination required by that family.
- Key CI and release Go caches from both nested module lockfiles; add quality
  contracts for the cache paths and both Cargo update entries. No build-speed
  measurement is claimed by this configuration change.

- Correct the four fixture-gated native editor `msg_send!` selector argument
  separators reported by strict native Clippy, preserving selectors, argument
  order and superclass dispatch. Exact-source native Clippy and the nine-stage
  compiler sequence passed on ab647613; native Editor runtime acceptance still
  fails as recorded above.
- Make native Markdown layout reconciliation idempotent: skip equal scroll-frame
  and visibility setters while still recomputing geometry and applying changes
  on resize or detach/reattach. The fixture captures initial attached geometry
  and defers its result until existing composition assertions finish; later
  geometry checks use a fresh post-preview baseline for same-bounds setter
  skips, one-pixel resize/restore and same-host reattachment. The code compiled
  on ab647613, but the Editor case failed before those later layout assertions;
  no performance gain or composition fix is claimed.

- Keep fast Next app and embedded Rust helper artifacts in one private worktree target cache, and isolate symbol-rich diagnostic builds under `target/diagnostic` by default while preserving explicit cache overrides and artifact selection. Speed measurements remain pending.

- Make optimized Next builds default to LTO off, 64 codegen units and local incremental caching, with an explicit diagnostic mode for symbols and verbose logs. Apply matching settings to the app and Rust helpers, verify all seven signed package artifacts and publish source/compiler/hash evidence. Select installed CLI binaries from actual Cargo artifacts to honor configured targets.

- Install the official Rust LLVM tools component with both pinned toolchains and Next CI, so stripping native artifacts uses the compiler-matched LLVM runtime.

- Replace Chau7 Next's legacy snippets event binding with current typed FSEvents and dispatch SDK bindings, preserving one recursive stream, bounded snapshots and background teardown. Release callback state after native delivery finishes; verify in-place changes, start failure and in-flight disposal with owned files.

- Pin Chau7 Next and Rust helpers to Rust 1.99.0 and pin the Next CI actions to reviewed current releases. Native parity keeps its existing deadlines and requires the exact installed compiler.

- Review and pin the new GPUI source inventory for duplication checks, retaining the 2% threshold and checks on modified or added files. Clarify initial rebase hashes versus the complete final modification ledger.

- Upgrade Chau7 Next to GPUI Kit 0.7.3 and the matching GPUI 0.3.9 family, rebasing the complete Software window backend and native ownership fixes. Preserve verified fork provenance, historical patches and packaged license notices; full-app native acceptance of the upgraded engine remains in progress.
- Use Base64 0.23 runtime-detected AVX2/NEON decoding for Kitty image payloads with scalar fallback, preserving padded STANDARD bytes, malformed-input rejection and existing image limits. No measured speedup is claimed.

- Upgrade owned Chau7 Next SQLite, SHA-256, Base64 and TOML dependencies together with the four Rust helpers, preserving configuration serialization, canonical hashes, checked integer conversions and the terminal C header. Transfer pending PTY queues without collecting into a second vector; the GPUI family upgrade is coordinated separately.
- Align local and CI quality tools with Node 26.11.1, Python 3.15, pnpm 12 and current formatter/audit releases. Retain the provenance-checked duplication gate and its 2% threshold; update local Swift helper comments for formatter compatibility.
- Update the relay Workers, Vite and Vitest 5 cohort with explicit supported Node versions and a filesystem-cache compatibility setting for worktrees containing spaces. Refresh Go helper dependencies while retaining the SQLite driver's required libc version.

### Added

- Add a separate optional native accessibility fixture for owned macOS
  windows: verify localized tab labels/selection, the timeline slider and actual
  AppKit press/increment/decrement actions. Preserve the original native matrix
  and expose process-local locale selection for this fixture. The fixture
  compiled on ab647613 but was not run because the earlier Editor case failed;
  VoiceOver acceptance remains separate.

- Record scoped PRF-002 acceptance for Chau7 Next's whole-window Software
  backend and automatic unavailable-device fallback, including localized
  Settings, signed normal-package MCP/performance/quit checks and isolated
  synthetic-run persistence. Full-quality/CI results for the final docs-only
  revision and the separate Mac hand-test checklist remain distinct.

- Introduce Chau7 Next as an isolated Rust/GPUI macOS test app alongside Chau7, with its own bundle, data folders, helper ports and MCP bridge. Track parity against the current Swift sources in `docs/rust-port/`; full current parity remains in progress.
- Expose Chau7 Next runtime identity and numeric performance snapshots through MCP and bounded JSON reports, including CPU, RSS, main-thread heartbeat, per-pane latency percentiles and feature timings.

- Show selected-tab tokens per second in the overlay across proxied Anthropic, OpenAI, and Gemini streams, with Claude Code and Codex transcript rates for direct CLI sessions; estimated readings are marked and explain their source and timing. Keep transient rate readings in a bounded recent-tab cache.

### Fixed

- Fix the optional native accessibility fixture's borrowed/owned error type
  inference reported by native-feature Clippy, preserving the same messages
  and native content-view behavior. The correction passed native-feature
  Clippy in the ab647613 compiler sequence; its native runtime case was not
  reached after the Editor failure.

- Localize Chau7 Next tab accessibility labels and rename hints, timeline
  command/status/playback labels and controls, and the dashboard Timeline title
  through existing Swift catalog keys. Add five-language pure assertions for
  the accessibility strings and actual command-status classification.

- Correct the Debug Console shortcut in Swift and Next help to the current default (⌥⌘L), and document Chau7 Next’s AI Terminal Logs Command Palette access.


- Preserve the native background-Warm predicate and deadline while recording actual memory, selection and window state on timeout to diagnose the remaining fallback acceptance failure.

- Prepare native editor responder changes outside GPUI application borrows as well as dispatching the event outside them.

- Exercise Chau7 Next native window reveals with a single owned key/front sequence before activation, preserving visibility, key-window and live-frame acceptance. Add immediate editor event diagnostics; full combined native acceptance remains pending.

- Serialize only the five native vendor tests using private AppKit pasteboards and verify the image fixture starts empty, preserving existing clipboard assertions after an observed cross-test filenames result. Production clipboard behavior is unchanged; combined validation remains pending.

- Register native Settings regional-format controls for actual hit testing and await the restored selected split's real PTY activation before asserting its pane state. Preserve existing selection, parked-tab, visibility and timing checks; combined native validation remains pending.

- Move Swift recovery-helper comments inside the local function for current SwiftFormat compatibility, without changing recovery behavior.

- Keep the GPUI Metal headless constructor implementation behind the same test and benchmark feature gates as its type, restoring ordinary builds without fixture features. Preserve the original vendor provenance and record the source hash transition.


- Make the Swift resume-prefill readiness regression observe actual terminal input delivery instead of an unrelated timer, preserving the not-ready assertion, exact text and existing two-second deadline.


- Pin the native Settings regional-format environment contract in ordinary unit tests, keeping fixture constants covered when optional native fixtures are disabled and retaining strict warnings-as-errors checks.


- Display the restored-scrollback counter with the current OS number format, including localized zero, matching Swift without untranslated suffixes. Preserve configured values and stepper bounds.


- Exercise Spanish Settings search and independently selected regional usage formats through visible controls in an owned native window, verifying persistence and summary values while retaining the animation deadline.


- Make the short-lived PTY burst regression enforce its intended ten-second wall-clock ceiling under adaptive polling, retaining the complete output assertions and requiring observed closure before the deadline. Keep all interruption tests under strict helper lint checks.

- Retry interrupted PTY reads within a bounded budget, then yield without closing the terminal. Preserve buffered HUP output and allow other terminals to progress; verify retry, yield and resume behavior with injected reads.

- Verify automatic Next retention and compaction inside the admitted background worker, including ownership before UI publication. Preserve the real maintenance and fresh-install retention regressions.

- Fence final telemetry panic and stale-generation test snapshots against cache refresh expiry, preserving closed-admission assertions even when CI runs slowly.

- Reject native Settings animation observations at or beyond the existing 500ms deadline even when the late frame reports completion, retaining actual-frame and target visibility assertions.
- Prepare the isolated native editor fixture's owned active/key window before awaiting visible deferred restoration, preserving its five-second wait and composition assertions. This setup correction awaits combined native acceptance.

- Drain all accepted Chau7 Next quota, latency and maintenance operations independently of UI publication; foreground timer cancellation releases only its monitor lifetime guard without waiting for queued future destruction.

- Admit Chau7 Next telemetry initialization and snapshot reads on the background executor before queuing UI publication, so graceful shutdown can drain accepted reads without requiring another foreground callback.

- Record Chau7 Next shutdown phase timings and retain failed worker, history, restore and telemetry outcomes before writing a clean termination marker. Expose an explicit native observer completion policy while preserving GPUI's default timeout. Next opts into completion after the transitive telemetry admission correction; combined native acceptance remains pending.

- Reconcile Chau7 Next repository tab groups after setting changes, paint complete grapheme clusters, recover file watches across replacement, and preserve runbook save/execute guards. Add Spanish, counted UI strings and selectable regional number formatting.

- Preserve MCP socket ownership across server restarts, detect closed/replaced listeners, and honor the guarded rebuild quit deadline even when AppleScript stalls.
- Update both Chau7 Go modules to 1.27.2 for upstream standard-library security fixes.
- Retry live terminal redraws as soon as Metal releases an in-flight frame, and record PTY-to-main/GPU latency plus skipped-frame counts per view.
- Apply Markdown styling immediately while typing in side-panel files, restyle downstream content after fence edits, and protect runbook save/execute operations from data loss and stale terminal routing.
- Make iOS remote connection errors visible and add a direct re-pair action for failed connections.

## [0.5.0] - 2026-10-07

### Highlights

- Improve terminal responsiveness with background repository queries and remote-frame encoding, coalesced state updates, bounded regenerable caches and asynchronous tab/session approval flows.
- Restore watch registration after a recovered stall and capture shorter main-thread stalls with heartbeat-aware diagnostics.
- Correct TUI copy/paste line joining, input click positioning and dedicated Home/End keys while preserving native TUI mouse reporting and ordinary shell copy formatting.
- Preserve multi-window tab restoration through ordered durable bundles and recover newer full bundles after an abrupt exit.
- Improve the iOS companion's compact tab picker, terminal row alignment, native selection and pasted composer text.
- Preserve canonical remote pending prompts and bound pending/push-registration retention.
- Correct measured token, cache and reasoning attribution across providers; retain raw evidence and label partial coverage.
- Update native/service dependencies and enforce Go race tests, vulnerability checks and real Workers-runtime security regressions.

### Remote migration

- Relay authentication now uses provisioned, device-namespace and role-scoped v3 credentials with bounded rotation and revocation. Updated clients require provisioned bundles and fresh pairing QR codes; coordinate the relay and client rollout using [the credential migration guide](https://github.com/Aeptus/chau7/blob/v0.5.0/services/chau7-remote/docs/CREDENTIALS.md).
- Startup fails closed when credentials are missing or invalid. Provisioning preserves the existing wrapped identity and paired-device trust. Pairing exposes only the phone role credential; displayed/copied device details omit credentials.
- Removed the MAGI CLI, protocol, installer and bundled skill. Generic MCP agent launch, events and terminal capabilities remain available.

### Validation and remaining investigations

- Source changes passed native build/tests and applicable iOS, relay, Go race, lint and dependency gates before merge. Distribution verification additionally checks artifact versions, signatures and checksums.
- Intermittent macOS hangs and installed-workload latency remain under investigation in [#142](https://github.com/Aeptus/chau7/issues/142); this release does not claim that every spinner is eliminated. Physical iOS choice-prompt acceptance remains in [#196](https://github.com/Aeptus/chau7/issues/196).

## [Development history] - through 2026-10-07

The accumulated development entries below preserve the detailed source history leading to 0.5.0.


### Security

- Relay admission now uses provisioned device/role credentials and v3 key IDs, with bounded rotation and namespace revocation. Remote startup fails closed without an owner-only matching bundle. The secure pairing QR contains only the iOS role credential; displayed/copied device details omit credentials. Identity and paired-device trust survive provisioning and rotation. Legacy pairing metadata can still decode, but requires a newly provisioned v3 QR before connecting; no global-secret fallback is used. Credential readers reject named pipes before waiting for a writer, keeping invalid provisioning paths from blocking startup.

### Maintenance

- Staged Worker formatting installs locked package tools when missing, including fresh full-suite CI runners that bypass affected-file Worker builds. Installation and formatter errors still fail the gate; already installed formatters retain the normal write/check and staged-tree verification.

### Fixed

- Core-only Swift package graph checks retain isolated scratch paths and all graph assertions, allow up to two minutes for a cold toolchain under concurrent native CI, and report process timeout/signal failures explicitly.

- Review setup stays open until asynchronous launch succeeds, preserves configuration on denial or failure, displays errors in the sheet, and prevents duplicate launches while consent is pending.

- Keep scripting tab creation and Dashboard agent/review launches off the main thread so approval sheets remain available and responsive.

### Maintenance

- Affected-file relay and issue-worker quality gates install their locked Node dependencies before validation, so fresh CI checkouts do not depend on previously installed local tools. Failed installation or package checks still fail the gate.

- Update terminal, Markdown and CLI Rust dependencies together, regenerate their compatible lockfile and preserve integer terminal exit status across the Alacritty API change.

- Quality-runner Swift manifest checks use temporary scratch directories so concurrent native builds cannot hold their package lock and exhaust the manifest timeout. The real Core and full-app graphs remain validated.

- Tab and bulk-close confirmations use asynchronous, main-owned sheets with a five-minute expiry. Late or stale decisions fail closed; new tabs created while a bulk decision is pending survive, and warning suppression only changes after approval.

- Updated Alacritty Terminal to 0.26 and preserved integer child-exit reporting for normal and signaled exits across the unchanged C ABI.

- Published a dated, deduplicated Swift concurrency diagnostic inventory and component ownership plan; historical counts remain labeled and warning promotion stays gated on resolved boundaries.

- Python MCP tooling now uses the SDK v2 MCPServer API and pins the tested SDK/transitive graph. Pydantic retains its required exact core pairing; real SDK tool discovery and invocation are covered without scanning a target.

- Remote grid scheduling, one-job/latest-pending admission and delivery epochs now have one main-owned coordinator. The existing worker, owned-byte capture boundary and wire format are preserved.

- Late APNs invalid-token feedback only removes the registration version that failed, preserving concurrent refreshes and revocations.

- Relay pending snapshots expire after four hours, push registrations after thirty days, and authenticated pending deletion preserves replay protection. Transactional alarms and stale-read checks bound storage; privacy documentation distinguishes server-readable REST/APNs metadata from encrypted WebSocket frames.

### Changed

- Runtime session creation presents tab consent from its worker, and post-consent creation/adoption returns the committed mutation result even when tab construction exceeds the read deadline.

- Updated the relay and issue-intake Workers dependency groups together, including Wrangler 4.145.0 and matching Worker types. Both tooling graphs pin sharp 0.35.5 to remove the newly reported librsvg vulnerability without downgrading Wrangler.
- MCP tab creation and adoption now wait for asynchronous consent on the requesting worker, keep the AppKit event loop responsive, expire denied, and revalidate the exact tab or window before granting control. Consent defaults to a five-minute deadline; synchronous main-thread consent requests fail closed.

### Fixed

- iOS terminal glyphs use UIKit line origins instead of baselines, keeping TUI prompt text inside its background and cursor row in both grid drawing paths. Both canvas paths and the UIKit bitmap tests share the same draw function, covered at four text sizes with regular and bold fonts.
- iOS terminal output has a visible Select Text action and a frozen native selection view. Grid copying preserves graphemes, indentation, interior blank lines and logical wraps while omitting empty viewport-tail rows; clipboard paste remains editable, including a single newline, while keyboard Return retains the configured send behavior. Hidden cells stay masked, and delayed UIKit paste insertion publishes the editable composer contents without submitting them.

- Remote pairing repair for an already persisted peer no longer depends on a new state write or changes its trusted metadata.
- New remote pairing trust and session readiness are adopted only after the paired identity is durably saved. A wrapping or file-write failure preserves trusted state and reports pairing failure instead of authorizing an unsaved phone.
- Remote identity storage fails closed on unavailable machine identity or invalid wrapped keys, preserving the state file and explaining recovery instead of silently replacing identity or saving keys in plaintext.

- Session notes no longer recreate deleted repository/worktree roots. Preparation and restoration require an existing Git root, create descendants relative to its open directory, reject symlink escapes and report unavailable notes on failure while preserving existing contents. Focus precedence prevents an unavailable repository from redirecting notes into another split; symlinked Git markers remain supported.

- Queued parent-directory events preserve the recovered target watch, preventing unnecessary source replacement and observation gaps. File observation also includes size-change events for in-place appends; recovery remains bounded without restoring idle polling.
- Both Go modules now run race-enabled tests and an uncached, pinned govulncheck audit during PR/pre-push validation. Security/context/body-ownership linters are enabled; relay I/O inherits shutdown cancellation, wire lengths are checked before conversion, and proxy diagnostic output escapes injected control characters. Swift advisory coverage and reviewed trust-boundary exclusions are documented explicitly.





### Fixed

- Repository stats TTL/dirty-refresh tests now wait for the published snapshot rather than the background loader counter, avoiding a request-order race in the native validation gate.

- Pending relay snapshots preserve session ordering, numeric prompt dates, pane targets, multi-select mode, approval severity and preformatted push text. Malformed ordering metadata is rejected before storage; invalid target fields cannot silently become unscoped prompts.

- Relay replay protection handles property-name nonces safely and fails closed at its live-entry limit; push registrations retain those names. Concurrent APNs provider-token requests share one mint, with real Workers-runtime regressions covering replay, routing, storage, WebSocket replacement, backoff and recovery.

- Short main-thread freezes now trigger diagnostic sampling after two seconds, with a 60-second cooldown preserved across watchdog replacements. History adoption logs identify changed fields, and history/routing timings attribute slow UI work.
- Repeated identical terminal state and AI identity updates skip unnecessary callbacks and routing invalidation; history adoption batches observer callbacks without delaying ordinary lifecycle changes.
- Remote terminal snapshots capture dirty rows and assemble/encode owned bytes on a background queue. Unchanged frames are suppressed, pending captures are coalesced, and reconnect/tab/pane changes reject stale frames while preserving the existing wire format and legacy backend fallback.

- Copying from AI TUIs and alternate-screen apps automatically joins displayed lines and removes screen indentation, preserving tokens split across unspaced boundaries and separating indented argument continuations. This also flattens intentional multiline TUI content; ordinary shell copies retain their original formatting.
- Dedicated Home/End keys and click positioning follow application cursor mode. Automatic clicks position within the live logical input line, including soft wraps and Unicode characters, without navigating history from output rows or scrollback. Native TUI mouse reporting is unchanged.

### Changed

- Regenerable terminal caches have a 64 MiB global target in addition to the per-tab limit, preserving selected panes and authoritative terminal/restoration state. The remote viewport cache is bounded to 4 MiB and reports retained bytes separately.
- The existing Swift test suite enforces encoding and main-queue responsiveness budgets over 190 samples across repeated 19-viewport workloads, distinguishing tail percentiles and tolerating an isolated scheduling pause. End-to-end release validation is documented in `PERFORMANCE.md`; these component checks do not establish installed-app typing latency.

- The iOS session picker shows only the active tab title and uses compact padding to leave more space for terminal output while retaining its 44-point touch target.

### Removed

- Removed the MAGI CLI product, protocol implementation, installer and bundled skill. Generic MCP agent launch, event handling, skills and terminal path lookup remain available. The protocol is archived with a removal note.

### Changed

- Dependency ownership uses one Rust workspace lock and checked shared Swift pins; update coverage includes all maintained services and platforms. Local review configuration has a tracked example and repository text has an LF policy.

### Fixed

- Proxy charts, model/provider summaries and repository/hourly/daily totals normalize cache/reasoning subsets per request before aggregation using the shared provider policy. Recent-call metered totals preserve raw observations, missing counters and stored cost.

- Persisted proxy request identities and measured/cache run attribution, rejecting overlaps and half-open window mismatches. Retained backfill and lifecycle updates are idempotent; run coverage remains explicitly partial and derived summaries are not counted twice.

### Fixed

- Proxy usage separates inclusive OpenAI/Gemini cache counters and OpenAI reasoning before canonical aggregation and pricing, so those tokens are charged and counted once. Raw evidence and its pricing version are retained; historical prices are not silently rewritten.

### Fixed

- Repository totals preserve known tokens when optional counters are missing and subtract retained measured proxy overlap once when combining cost sources.

### Changed

- Repository reads now have a dedicated MCP query owner and shared event-filter policy. Terminal control captures UI snapshots and tab aliases; worker-side metadata/statistics and the existing JSON contracts are preserved.

### Fixed

- Release jobs pin action revisions, reuse one built distribution, limit publication permissions and signing-key access, and always clean runner signing material. Manual validation cannot publish or access signing secrets.

### Fixed

- Source packaging rejects a missing terminal emulator with its build command; developer setup pins required tools, installs/verifies hooks and runs both Python suites. Distribution packaging reuses freshly built Go backends.

### Changed

- Serialized usage refresh caches and rejected stale selections; Metal pipeline pairs are synchronized per retained device. MCP command approvals use main-owned sheets and expire closed on the worker, removing the shared callback result and nested command modal loop.

- Added a Core-only Swift test graph with a separate reusable cache; pure tests no longer require compiling the macOS executable, while normal CI retains full app build and integration validation.

- Updated relay TypeScript to 7.0.2 and verified Worker typechecking, tests, formatting, and dry-run builds while preserving the current Wrangler security baseline.

- Updated Cloudflare Worker types to 5.20260927.1, checked against the current Wrangler build.

- Updated relay Prettier to 3.9.9; source and tests pass the new formatter.

- Updated the proxy SQLite driver to v1.59.0 with consistent transitive modules, verified by module integrity and race-enabled database and proxy tests.

- Updated remote cryptography to x/crypto v0.57.0 and x/sys v0.48.0, with Go 1.26 matching the dependency requirement.

- GitHub validation and release workflows now use actions/setup-go v7; pull-request CI exercises the same action as release validation.

- Scripts-only package edits validate against indexed lockfile declarations; dependency drift remains blocking.

- Pull-request CI now prints complete grouped quality diagnostics after failures, retaining the compiler and test errors hidden by abbreviated gate summaries. Window teardown fixtures emit fixed stage labels to identify runtime aborts. CI and release validation select Xcode 26.6 on macOS 26 so actor-isolated teardown uses the modern Swift runtime.

- Chau7 Remote now has a dedicated keyboard show/hide control, separate from the terminal shortcut-row toggle. The agent activity card above terminal output has been removed, so the output begins directly below the tab bar; approval controls remain available in Approvals.

### Fixed

- Hang manifests record heartbeat progress before and after sampling, bounded main-thread stack families and watchdog identity, so a sample overlapping recovery is explicit rather than mistaken for a persistent teardown stall.

- MCP socket writers admit bounded frames asynchronously, handle partial writes and isolate slow clients; deadlines include queue wait, bridge connect cannot block past its retry budget, and incremental framing scans each byte once. The stdio bridge restores complete handshakes before queued calls and reports interrupted request IDs without replaying commands whose execution is uncertain.

- Hang sampling has a ten-second helper deadline and bounded diagnostic retention (40 bundles, seven days, 64 MiB). Manifests record build identity and timeout/truncation outcomes; watchdog health uses monotonic time.

- Read-only MCP requests return a retryable UI-timeout error instead of waiting indefinitely. Expired queued reads are cancelled, terminal output uses bounded tails, and response formatting and provider-log fallback flushes stay on the MCP worker.
- Read-only MCP requests return a retryable UI-timeout error instead of waiting indefinitely. Expired queued reads are cancelled, terminal output uses bounded tails, and response formatting and provider-log fallback flushes stay on the MCP worker. Short readiness deadlines remain ordinary readiness timeouts.
- Dashboard proxy health tasks start on their publishing actor, avoiding a nested cross-queue task transfer that crashed the native compiler during validation.

- Pending local command approval blocks MCP execution and input, exposes a truthful readiness reason, and requires an existing live PTY before deferred consent can resume.

- Automation submissions wait for consent before sending their body or Enter; delayed approved submits are discarded if pane or input context changes.

- Dangerous-command approval and rejection alerts now use asynchronous sheets, so remote input cannot strand the main dispatch queue in a modal loop. Deferred consent is one-time and bound to the original pane, PTY, directory, and input; edited or replaced contexts are rejected. Remote sends review the complete submission before writing its body or scheduling Enter and expose pending approval through session status.
- Core-only tests refresh manifest discovery on every run so newly added regressions cannot be silently omitted by a cached dynamic test list; compiled Core artifacts remain reusable.

- Failed Git probes no longer crawl non-Git directories. Changed-file lists are capped at creation, mutation, decoding, and encoding with visible truncation; oversized legacy lists are repaired. Backup archives now enforce per-file and total-byte budgets while preserving the latest restore regardless of archive size.

- CI prepares a simulator runtime matching the selected Xcode SDK and selects a concrete device ID before compilation, avoiding missing iPhone destinations on runner images. The iOS gate caches by the explicit destination.

- Repeated local IPC listener stop/deinit relinquishes descriptor ownership immediately while its dispatch cancellation handler closes exactly once, preventing delayed double-close corruption of reused descriptors. Accept events use their own listener descriptor.

- Rust iOS target checks consume the complete installed-target list, preventing intermittent false missing-target errors from SIGPIPE under pipefail.
- CI installs pip-audit for the tracked Python project and verifies audit tools before full-suite compilation.
- CI prepares iOS device and simulator targets for the pinned Rust compiler; Xcode terminal builds resolve the same workspace toolchain. Updated anyhow to fix RUSTSEC-2026-0190 without suppressing the dependency audit.
- MCP repository metadata queries copy only cached observable metadata on the main actor, then read files and aggregate statistics on the client worker so analytics database waits cannot freeze the UI. Proxy latency refreshes release the database lock before decoding rows and use a faster ISO8601 value parser with legacy-format compatibility. Blocking-operation regressions verify main-actor progress and concurrent database reads. Parenthesized latency eligibility prevents positive TTFT rows from bypassing repository, timestamp, and success-status filters.
- iPhone terminal scrolling converts wrapped display rows before clamping source history, keeps drag and deceleration under UIKit control, and coalesces gesture destinations once per display refresh. Both canvas paths draw only visible rows; full-screen TUI panning uses a viewport-sized layer instead of a source-grid-sized backing surface.

- Chau7 Remote now opens its searchable session picker at the selected iPhone tab, preserves browsing position during metadata refreshes and automatic reconnects, and avoids restarting the stream when the open tab is tapped. Session rows show project, branch, provider, and tab number.

- Terminal polling now takes locks immediately or yields, and processes output in bounded batches. Agent status reads discover file-backed sessions in the background with coalesced requests, main-actor completion, and stale-result protection. CPU fallback rendering caches styled glyph lines with bounded storage instead of shaping identical text for every cell on every frame.
- OpenCode now keeps its own provider identity through detection and tab restoration, replacing stale Codex metadata. Tabs with an explicit OpenCode session ID restore with `opencode --session <id>`; plain project launches retain OpenCode identity without inventing a session ID.
- The agent dashboard no longer crashes the app while polling. Its refresh runs on a background queue and read each tab's `effectiveStatus` there; once a tab carried an AI provider and session id, that read reached `MainActor.assumeIsolated` off the main thread and trapped (`EXC_BREAKPOINT` on `com.chau7.agent-dashboard.refresh`). Tab state is now copied into a `DashboardLiveTabState` value inside the existing main-thread hop, and snapshots are built from that value.
- Terminal-session property observers no longer trap when they fire off the main thread. The routing-index invalidations in the `currentDirectory`, `activeAppName`, `liveAgentName`, and `lastAISessionId` observers, plus `applyAgentIdentity` and `updateLastDetectedApp`, used a bare `MainActor.assumeIsolated`. `deinit` clears `liveAgentName`, so releasing a session with a live agent from a background queue would crash. They now use `MainActorBridge.run`, which runs inline on main and otherwise hops with `main.async`.
- Chau7 Remote now preserves full-screen OpenCode and other cursor-positioned TUIs on iPhone. The Mac reports alternate-screen state and sends coalesced host-grid checkpoints; iOS paints those cells at 1:1 size with horizontal and vertical panning, while normal terminal output keeps its existing reflow.
- Updated pinned Wrangler tooling for both Workers and the relay’s matching Cloudflare type definitions so dependency audits pass with the upstream Undici and Sharp fixes.

- Completed actor boundaries for live tab, split-pane, notification, and control-plane state so reconciled main/integration sources build from a clean checkout. Readiness, agent-launch, and output-stability polling stay off-main; logging captures configured paths before entering its queue. Local CI follows the declared strict-concurrency warning rollout while compiler errors and failing tests remain blocking.

- Telemetry retention now covers the tables the run cascade cannot reach. `turns.run_id` and `tool_calls.run_id` are declared `REFERENCES runs(run_id) ON DELETE CASCADE`, but `usage_evidence.run_id` and `provider_latency_samples.run_id` are bare `TEXT` and `remote_client_events` has no `run_id` at all, so pruning runs could never remove them and no other path deleted them. The three largest tables in the database grew without bound while retention reported itself healthy. They are now pruned on their own timestamps, independently of the run prune (which short-circuits whenever no run is old), with one shared VACUUM per pass. Adds an `observed_at` index so the prune is not a full scan.
- The provider-quota snapshot log is now bounded on disk and in memory. `provider-quotas.jsonl` had no cap, no rotation, and no retention, while its loader read the whole file and ran `JSONSerialization` over every line on a 30-second timer to use only the last 600 seconds — so parse cost scaled with total history rather than with the window consumed, which is an out-of-memory failure rather than a slow one. Reads are now capped at a bounded tail with line alignment, and the file is compacted through the existing `LogFileCompactor`.
- OpenCode's CLI is now recognized as a terminal agent, including when launched with a project directory.
- SwiftLint now uses measured warning/error budgets for file, type, function, and complexity size; `--strict` makes those warnings blocking. Force-try, force-cast, and observer-detachment checks are enabled, with unsafe call sites fixed and notification observers removed through retained tokens.
- Staged quality gates now invoke Gitleaks, run the forbidden-path and 5 MiB blob guard, and register the advisory Chau7 pre-commit review. The unused duplicate release-tag script was removed; CI installs the supported Gitleaks version.
- SwiftPM targets now enable complete strict-concurrency checking as warnings. The two dashboard main-actor hops explicitly assert isolation, and the remaining known race findings are tracked before warnings become errors.
- Pull requests to `main` now run registry-backed affected checks, expanding to the full suite for high-impact changes, plus staged-file checks. CI selects Xcode 26.3 for iPhone 17 simulator tests, and the workflow policy requires both pull request CI and release validation.
- The remote issue-report authorization call site now conforms to the repository's SwiftFormat indentation rule, keeping the newly enabled full-suite check clean.
- Claude status-line installation now leaves `~/.claude/settings.json` untouched when the file cannot be read or contains invalid JSON, and reports the failure instead of replacing the user's settings.
- Remote bridge IPC now creates its socket with owner-only permissions (`0600`) inside an owner-only app-support directory (`0700`).

- Remote control no longer has a single unrecoverable point of failure. The local IPC listener is now polled for liveness and restarted if it stops accepting, and the listener reconciles a desynced state on start. Previously the listener was started once at launch with no recovery path, so a torn-down accept source left the socket file on disk with nothing behind it; the helper then retried `connect()` forever against a dead endpoint and the phone sat on "Syncing tabs" until the app was restarted.
- The hang watchdog now retires once the main thread is advancing again. It was written to supervise "until the parent dies", so a single stall seven seconds after launch left a child process alive for over twelve hours, holding a process slot and a copy of the app's inherited file descriptors including the remote IPC socket. Its lifetime rule is now a pure, tested policy with a grace window and a hard bound.
- iOS issue reporting no longer breaks the app build. `submit()` referenced the `RemoteClient` passed to `IssueReportDraft.init` without retaining it, and the file did not import `Chau7Core`, so the `RelayToken` minting call was unresolved. Both errors (and a follow-on "unreachable catch" warning) were introduced with the in-app issue reporter and are unrelated to terminal performance.

### Stability hardening

- The Mac now advertises each tab's live PTY width in the tab inventory, and the iPhone uses it to size its own terminal emulator. Previously the iPhone sized its engine to the phone viewport, so full-screen TUIs drawn for the Mac's 100+ column terminal were hard-wrapped at about 40 columns and arrived already fragmented and scrambled. The engine now ingests at the source width with no hard-wrap, and the canvas re-wraps that wide grid down to phone-width rows for display, so logical lines read top-to-bottom instead of fragmenting. The Mac's own view is unchanged: the field is a read-only announcement, and older Macs that omit it fall back to the previous behaviour.
- iPhone rich-renderer cell metrics are now derived from a single font measurement and a correct baseline. Text was drawn with a negative baseline offset (mixing a CoreText line box with UIFont.lineHeight), stacking every line into the row above it, and the cell width was inflated ~12% because it rounded the monospaced advance up instead of using it, loosening character spacing. Cell width, row height, and the glyph baseline are now one coherent unit, and the Text Size setting — previously ignored by the canvas — actually drives the font, with the engine grid, canvas, and scroll math re-sized together.
- The iPhone rich terminal renderer now declares its viewport unconditionally, so it can actually start. Previously the canvas view was only mounted once a render state existed, but a render state is only published after the store learns the viewport, and only that view reported it — an unbreakable cycle that left the shipped default showing a permanently empty terminal, since rich mode deliberately does not feed the plain-text fallback.
- Terminal output stripping now consumes every ANSI escape introducer instead of only CSI, so OSC, DCS, PM, APC, charset-selection and 8-bit C1 sequences no longer print their payloads as visible text. Previously the cwd report that zsh and fish emit on nearly every prompt rendered as a literal 7;file:///... prefix on each line. Lenient handling of a bare ESC in front of ordinary text is unchanged.
- Four main-thread stalls are removed. Remote-agent resolution now runs entirely off the main actor — the Go checkout walk, the bundled-helper copy, and the byte comparison as well as the compile — because an `async` main-actor function does not release the actor for its synchronous sections, so moving only the compile left the UI blocking exactly as before. The compile itself uses a concurrent drain with a deadline, so a build producing more than 64 KB of compiler output can no longer deadlock. Because resolution is now long enough to suspend, remote-agent startup carries a generation guard so a second caller cannot launch a duplicate agent, and a stop issued mid-resolution can no longer be a silent no-op. The MCP bridge install moved onto the listener queue, resolving the `clonefileat` startup freeze documented in that code. Terminal shutdown shares one cached process-table snapshot instead of spawning `ps` once per session on the main thread, and Metal frame admission no longer waits up on a busy GPU.
- Self-terminating SwiftUI rebuild loop in notification history removed: the tab applied an `.id(...)` identity token that its own `.onAppear` rewrote, so every appearance tore down and rebuilt 100 rows forever. Task-candidate countdowns are now lifecycle-scoped and stop when the banner is confirmed, dismissed, or replaced, and a drain thread waiting for a terminal that never arrives now backs off instead of waking 20x a second.
- Chunked Kitty graphics accumulation, the OSC 8 hyperlink table, and oversized pooled cell buffers in the Rust terminal core are now bounded. Each cap releases capacity rather than only clearing length, the hyperlink table is included in the terminal memory report so the memory budget can see it, and a saturated hyperlink table resolves to "no link" instead of silently rendering every later link as one wrong URL.
- Issue reports from paired apps now require single-use v2 HMAC tokens scoped to issue intake; the Worker rejects browser writes and replays, validates labels and payload sizes, and enforces a strict per-IP limit.- Opening a repository agent dashboard no longer traps on duplicate runtime sessions: active sessions are unique per tab, stop cleanup preserves any replacement session, provider indexes stay consistent, and dashboard refresh tolerates legacy duplicates.
- Remote memory bounds are now real. The iPhone receive queue's byte budget was advisory only: grids were shed first, but once they were gone nothing was ever removed, so a large output burst grew the queue until the app was jetsammed; already-suppressed output frames are now dropped, which is safe because their visual content was being discarded for a checkpoint anyway and the replay guard only needs monotonic sequence numbers. The Rust replay buffer is no longer re-copied in full on every output frame while a live playback exists (it had exactly one reader that short-circuited), is trimmed to a low watermark so the copy is amortised, and resyncs to a UTF-8 boundary. Terminal scrolling now forwards a normalised fraction resolved against the engine's live history size instead of a row count captured before the mutation was queued, which made the viewport drift further back the longer a session ran.
- Remote session recovery is now rate limited and HELLO is identity-checked. HELLO is cleartext, so it is the one frame a hostile relay can inject freely; it previously had only its nonce read, so any injected HELLO forced a re-key, and eight junk frames forced a session reset, either of which could be repeated at line speed so the session never settled. HELLO now has to name the paired device and Mac key fingerprint, epoch resets are budgeted per window with escalation to a backoff-governed transport restart, a successfully decrypted frame restores the budget, and the budget ages out so a session that legitimately re-handshooks later is not wedged.
- iPhone protected-action confirmations now target the terminal they were composed against, and are refused outright if that terminal has gone away, so a confirmed destructive command can no longer be retargeted at a different shell by a tab switch or deep link. Live Activities now honour the lock-screen privacy setting, are adopted across process restarts instead of leaving an orphan and creating a duplicate, become stale when their updates stop arriving, and are no longer force-dismissed on every reconnect attempt. Actionable notifications whose request was resolved elsewhere are pruned on launch and on every authoritative snapshot, and notification authorization is re-read on every foreground rather than only when Settings is open.
- iPhone approval and prompt decisions are no longer lost to connection churn. Queued responses, pending prompt answers and deferred Live Activity actions now survive every automatic teardown instead of being cleared from inside the connection restart that push wakeups and deep links trigger; only an explicit Disconnect discards them. A lock-screen Allow delivered on a cold launch is held until the request is known rather than dropped, the background execution task is released only once a background session really ends instead of before its replacement socket opens, and background time is no longer requested while foregrounded.
- Opening a repository agent dashboard no longer traps on duplicate runtime sessions: active sessions are unique per tab, stop cleanup preserves any replacement session, provider indexes stay consistent, and dashboard refresh tolerates legacy duplicates.
- CTO now passes machine-readable git output (`--porcelain`, `-z`, and `--format`) through byte-for-byte, including empty and NUL-delimited output, so scripts and CI do not parse human-oriented summaries.
- The generated CTO command wrapper enforces that pass-through itself, before the optimizer is invoked, so machine-readable invocations reach the real binary even when the optimizer would otherwise have rendered them.
- Remote prompt answers now carry validated pane/prompt identities across iOS, the encrypted helper, and macOS. Direct keyboard input is pane-scoped too; stale targets and ambiguous legacy split input fail closed. All split panes publish status changes, and delayed protected-action approvals retain the originating terminal identity.
- Process hover-card cancellation no longer waits for a subprocess scan; stopped/replaced generations cannot publish stale snapshots. OSC 52 clipboard replies use the ordered background PTY writer, coalesce duplicate drain observations, and bound clipboard payloads.
- Healthy current restoration identities skip archive reads. Recovery scans metadata lazily, retains current layout/scrollback, and hydrates full winning pane payloads only when a legacy base lacks them. No backup deletion or migration is needed.
- Codex rollout discovery continues at a low-frequency interval after its initial retry budget. Missing transcripts remain repairable, including legacy failure stamps; repairs coalesce concurrent work and back off without starving other runs. Initial background extraction holds the same per-run guard as periodic and delayed repair.
- Truncated transcript usage and history are explicitly partial; sanitization, reconciliation, and later pricing preserve that status. Bounded reads remain bounded as files grow and preserve whole records at aligned tail boundaries.
- Guarded local builds limit Swift compiler fan-out to three jobs by default (`CHAU7_SWIFT_JOBS` can select another positive limit), reducing memory pressure on live terminal sessions.

- Background process/resource and Aethyme monitoring now drains stdout and stderr together, with bounded capture size, deadlines, and EOF on stdin. Partial output is never treated as a complete monitoring result or delivery claim, and a failed Aethyme command backs off the rest of its cycle.
- Remote Claude/Codex prompt detection caches parsed results, including negative results, by terminal output revision, input time, provider, and terminal identity. Unchanged prompts no longer recapture history on every timer tick; cursor redraws invalidate immediately, cache changes do not trigger SwiftUI observation, and fixed prompt regexes compile once.
- Guarded local builds parse Go's actual `vcs.revision=<sha>` metadata and reject missing or mismatched app/helper provenance before installation.
- Analytics database migrations add each cache counter on its own flag. Databases that already had `cache_creation_input_tokens` but not `cache_read_input_tokens` or `reasoning_output_tokens` previously skipped the whole block and could never acquire the missing columns.

### Added

- **Proxy Run Cost Attribution**: proxy-observed usage evidence is attributed to the enclosing telemetry run by tab id, session id, or project path, and reported as observed rather than estimated.
- **Reliable split-pane clipboard focus**: every visible terminal pane keeps mouse interaction enabled even when it is not the keyboard owner, clicking a passive sibling transfers AppKit focus before selection, and Cmd+C/Cmd+V route directly to the focused terminal. Re-selecting text clears the prior copy-on-select marker so an unchanged selection cannot leave the pasteboard stale.
- **Guarded Local Rebuild and Relaunch**: `Scripts/rebuild-and-relaunch.sh` validates source freshness and bundle provenance, builds into a fresh output directory before stopping Chau7, quits gracefully with bounded escalation, and atomically installs a verified app with a rollback backup. Dirty or stale checkouts require an explicit override, and session data is never part of the release operation.
- **Independent Main-Thread Hang Supervision**: A main-queue heartbeat is observed from a dedicated in-process queue and a separate same-binary watchdog process. After two seconds without event-loop progress Chau7 opens a lock-free terminal-paint circuit breaker so recovery can drain queued input; after four seconds the independent process captures one five-second `sample` plus a machine-readable manifest in `~/Library/Application Support/Chau7/HangDiagnostics/`. The watchdog never kills or relaunches Chau7, so app-owned PTYs, scrollback, and restoration state remain intact, and normal rendering pays only one atomic heartbeat update four times per second.
- **Aethyme Pull-Request Activity Delivery**: Chau7 now consumes Aethyme's provider-neutral durable outbox and delivers metadata-only review prompts to an exact tab and AI session only when that agent is idle at a ready input surface. Repository and session drift fail closed, busy tabs retry durably, older Aethyme deployments back off quietly, and explicit notify, resume, or same-PR review-and-push policy remains owned by Aethyme so other delivery adapters can share the coordination core.
- **iPhone Remote Frame Admission Diagnostics**: Five-second streaming summaries now distinguish frames received from frames successfully decoded and decrypted, count decode and authentication failures separately, and break admitted control traffic into HELLO, SESSION_READY, tab-inventory, snapshot, output, and terminal-grid categories. A stream of rejected ciphertext can no longer look like healthy live terminal delivery in an iPhone log.
- **Display-Paced iPhone Terminal Rendering**: Chau7 Remote now decrypts every frame off-main and gives all Rust terminal handles to a dedicated serial actor. PTY bytes are ingested immediately, immutable grids publish on the next 60/120 Hz display refresh, and rich mode avoids maintaining the hidden String/ANSI path. If ordered output exceeds the receive budget, encrypted sequence admission and control events continue while stale visual application fast-forwards to one authoritative checkpoint. Sequence-correlated five-second diagnostics measure every boundary from Mac capture/send through iOS receive, apply, engine mutation, state publication, view update, Core Graphics draw, and the next compositor refresh opportunity; cross-device values are explicitly estimated, while iOS-only values use one clock.
- **Media-Style Remote Terminal Transport**: macOS now micro-batches PTY output for at most 4 ms, sends modern replay/text clients snapshots only as initial or recovery checkpoints, and optionally wraps output with authenticated capture/send timing metadata. A dedicated encrypted checkpoint request lets overloaded phones resynchronize without changing the Mac's focused tab; older clients retain their compatible raw-output and legacy dual-grid behavior.
- **Loss-Aware Relay Backpressure**: The remote relay now distinguishes replaceable terminal-grid frames from ordered output and control traffic. A slow peer above the soft buffered-amount limit drops only grids, while the hard limit still closes the connection, avoiding silent corruption from arbitrary encrypted-frame loss.
- **Responsive iPhone Streaming Pipeline**: Chau7 Remote now drains WebSocket receives independently from ordered frame application, coalesces queued full-grid snapshots without reordering encrypted sequence numbers, and sheds only replaceable grids when its bounded queue is pressured. Rich replay seeds from the initial styled snapshot, visible plain-text refreshes use a bounded 50 ms cadence, hidden fallback work is skipped, and five-second performance summaries expose queue age, apply latency, decode/publish cost, bytes, and superseded grids.
- **Negotiated iPhone Terminal Representations**: Chau7 Remote now declares whether it consumes plain text, styled replay, or full terminal grids. macOS sends only that representation to current clients, retains the legacy dual stream for older clients, and coalesces full-grid capture to a latest-wins 15 FPS cadence so terminal output no longer triggers redundant snapshot work.
- **macOS Launch Continuity Evidence**: After the process acquires single-instance ownership, Chau7 persists a running marker with build and launch time, clears it on normal termination, and reports the prior launch as clean, abrupt, or unknown on the next start. Abrupt evidence is intentionally not labeled a confirmed crash because force-quit, termination, and power loss produce the same marker.
- **Correlated Remote Transport Diagnostics**: The long-lived remote helper now publishes its actual relay WebSocket state over local IPC, including reconnecting state and retry delay. Remote settings display IPC, relay, and phone-session status separately, while transition-only operational snapshots correlate those layers with stream mode and tab inventory count in both unified and durable app logs.
- **iPhone Issue Reporting**: Chau7 Remote can now create a private issue from Settings using the same HTTPS intake service as the Mac app. Reports include the user's description and a small environment snapshot, offer optional remembered contact information, keep recent diagnostics off by default with an explicit keystroke warning, preview the exact Markdown body, and retain a share-sheet fallback when direct submission fails.
- **Complete Restore Phase Attribution**: Per-tab restore telemetry now accounts for setup, tab lookup, focus resolution, repository grouping, and startup finalization in addition to command blocks, metadata, and resume scheduling. Early-return paths retain their completed phase measurements, closing the unnamed gap that previously made a long main-thread restore look like an expensive metadata or resume operation.
- **Privacy-Safe Provider Network Attribution**: Official provider-status requests now carry a short correlation ID in Chau7 diagnostics and identify only their owning component and normalized host. Success is trace-only, failures are warnings, and URL paths, queries, fragments, credentials, and tokens never enter the log, making redacted TLS/system diagnostics attributable without leaking request data.
- **Independent Runtime Identity Matrix**: Relay `/runtime` responses expose Cloudflare deployment metadata, proxy `/health` responses expose the proxy build version/SHA/timestamp and capabilities, and `chau7_runtime_info` now includes observed component identities alongside the app build. Diagnostics can prove which deployable actually contains a fix instead of treating an app rebuild as evidence that the relay or bundled helper changed.
- **Parseable App-Log Rotation With Launch Archive**: When `Chau7.log` reaches its size ceiling, the complete file now rotates to `Chau7.log.1` before the active log is reopened with a line-aligned recent tail. Launch and recovery evidence survives one rotation, and the current file can no longer begin with a truncated log record.
- **Per-Tab Terminal Memory Attribution**: The Debug Console gains an Observe → Memory tab that attributes resident memory per pane — Rust ring estimate (history + screen + alternate screen via a new `estimated_grid_bytes` debug-state field), session search/remote/restore caches, CPU-fallback grid copies, and the per-window Metal footprint (instance buffer, glyph atlas texture and CGContext, triple buffer). Reports are on-demand with no timers, grid dumps gain a `[memory]` section, and the work profiler now times scrollback replays and tab-switch-to-first-paint so responsiveness regressions are measurable rather than anecdotal.
- **Proactive Scrollback Reclamation**: Deselected tabs no longer keep their full scrollback ring resident forever. Warm shell tabs flush to disk after five quiet minutes (gated on the PTY byte counter, so a streaming build never flushes) and shrink to the viewport floor; agent TUI tabs compact on a longer window with capture-if-safe/shrink-always/replay-never-while-protected semantics — the read-only ANSI capture persists primary-screen history before shrinking to a 2,000-line tier, alternate-screen tabs shrink-only, and a live TUI is never replayed into. The viewport plus a resident tail always stays in RAM so tab switching still paints instantly, reloads replay asynchronously and visually atomically with post-flush output preserved, and a 500 MB aggregate budget riding the existing footprint timer flushes the largest warm tabs early. No new repeating timers anywhere.
- **Replay-Based Notification Attention Regression Suite**: Recorded-style Codex and Claude fixtures now replay through provider adaptation, semantic classification, turn reconciliation, and default styling. The suite locks down structured prompts, approvals, direct questions, conversational completions, same-turn suppression, later-turn reopening, failures, and state-only drops.
- **Structured Notification Delivery Outcomes**: Every notification-ledger transition now emits a correlated `notification_delivery` runtime event with canonical/raw semantics, routing, trigger, actions, banner/style results, rate-limit/drop state, and Codex prose confidence evidence. Debug consumers no longer need to infer delivery from free-form logs.
- **Confidence-Tiered Codex Feedback Classification**: Completed-turn prose now produces high, medium, or low confidence with explicit evidence. Enumerated choices and direct terminal questions request attention, while conversational questions remain low-confidence observations and preserve neutral completion behavior.
- **Optional Codex App Server Interaction Ingestion**: Chau7 can normalize `tool/requestUserInput`, approval requests, and `serverRequest/resolved` JSON-RPC messages into the existing authoritative Codex attention path. Shared prompt parsing and a multi-request tracker prevent protocol support from duplicating rollout or notification logic; the default PTY launch remains unchanged.
- **Codex Feedback Monitor Health**: The debug console now reports rollout discovery, unresolved discovery, active filename, observed-line and structured-record counts, and pending prompt count for each Codex tab. Monitor snapshots are queue-confined and tested across prompt and resolution transitions.
- **Shell Script Outcome Attention**: Chau7 now turns authoritative shell integration exits into default-on notices and tab attention for a conservative subset of commands: package scripts, executable script files, interpreter-launched scripts, and common build/test task runners. Successful scripts get the non-persistent green success style; non-zero exits get red. Dev-server starts reuse the existing output plus listening-port monitor, so the green `dev_server_started` event means the server is actually ready rather than merely launched. Generic shell completions remain opt-in, heuristic exits with no status cannot create false green success, and Ctrl-C/SIGTERM dev-server shutdowns stay quiet.
- **Non-Secret MCP Session Diagnostics**: Every MCP connection now records bounded, single-line initialization breadcrumbs with client/server identity, requested and negotiated protocol revisions, startup status, and a stable error class. Successfully initialized clients can call `chau7_mcp_session_info` to inspect the same handshake plus the resolved bridge and Unix-socket paths without exposing tokens or API keys.
- **AI Provider Service-Health Borders**: Chau7 polls the official Anthropic, OpenAI, GitHub, and Google Cloud status feeds once per app, normalizes provider-specific payloads into operational/degraded/outage states, and outlines the focused AI tab's window in orange for degradation or red for an outage. Observations expire after five minutes so a failed poll cannot leave a stale warning visible, and the Tabs settings page includes an exportable toggle for the border.

### Added

- **Proxy Version-Skew Detection**: `chau7-proxy` now advertises the wire features it implements on `/health`, and Chau7 verifies them against what the app requires once the proxy starts. A bundled proxy older than the app it ships with is reported as an out-of-date binary with the rebuild command, instead of surfacing later as an unexplained error from the upstream provider. A proxy too old to advertise capabilities at all reads as missing every one of them, and an unreachable proxy is never reported as a mismatch.

### Changed

- **Bounded Performance Telemetry and Persistent MCP Sessions**: Routine terminal-work and render-pipeline aggregates now emit one structured, identity-free sample per minute to a dedicated 8 MB `Chau7-performance.jsonl` with one whole-file archive, preserving `Chau7.log` for lifecycle and actionable fault evidence. Successful MCP connect/handshake/disconnect breadcrumbs are trace-only, and initialized Unix-socket sessions no longer expire after 30 idle minutes; peer close remains authoritative while a 30-second send timeout still protects against a client that stops reading.
- **Hard, Lossless Terminal Memory Budgets**: Warm non-TUI scrollback now has a 64 MB per-tab ceiling in addition to the aggregate 500 MB budget, and every shrink still persists and verifies the complete ANSI payload first. Regenerable Swift search/line caches are capped at 16 MB per pane, while fully invisible windows release their Metal instance buffers and glyph atlas/context on the existing 30-second maintenance tick. Live/selected PTY state and each window's latest triple-buffered frame remain resident, preserving data and instant tab switching; renderer resources rebuild from one authoritative full frame when the window becomes visible.
- **Generation-Based Dirty-Row Rendering**: The Rust terminal now preserves Alacritty viewport damage as per-row generations and exposes packed incremental snapshots to independent Swift consumers. Metal and CPU renderers request only rows newer than their own generation, rotating triple buffers catch up missed rows without stale content, grapheme offsets are remapped safely, and full snapshots remain the compatibility and recovery fallback.
- **Ordered Off-Main Session Durability**: Autosave now captures only AppKit-owned in-memory tab state on the main thread, then encodes restore indexes and writes bundles/backups on one serial utility queue. Provider artifact validation remains a restore-time boundary instead of rescanning Claude/Codex files every 30 seconds; provider-only evidence is preserved for deferred recovery, and termination synchronously drains every earlier save before app-owned shells close.
- **Off-Main Terminal Frame Preparation**: Rust grid snapshots, cursor reads, row-tint conversion, and full cell-to-triple-buffer synchronization now run on one user-interactive serial queue. AppKit consumes only a generation-owned prepared frame, visual bursts coalesce latest-wins without dropping PTY data, and late work from an outgoing split or tab cannot publish after renderer handoff.
- **Immediate Background Recovery Prefills**: Restored Claude and Codex tabs now queue their validated recovery command as soon as background identity hydration completes. The command is inserted without selecting, rendering, activating, or auto-submitting the tab, and later selection acknowledges the existing prefill instead of inserting a duplicate.
- **Release-gate formatting hygiene**: Swift source and focused tests touched by the integration now conform to the repository's SwiftFormat rules, keeping managed commits deterministic and preventing avoidable pre-push failures.
- **Configurable window backdrop and live presentation recovery**: Window blur is now an explicit persisted setting with an immediate apply path, restored sessions are excluded from idle grouping until they have fresh activity, and visible terminal views perform a guarded sync only when their window is actually visible. This keeps presentation responsive without triggering hidden-window feedback loops.
- **Frame-Budgeted Remote PTY Ingestion**: The hidden pre-protocol PTY accumulator now releases output after 4 ms instead of 50 ms. Combined with the existing 4 ms protocol micro-batch, locally produced text reaches the transport within one 120 Hz display frame under normal scheduling while retaining bounded batching for dense output bursts.
- **Instant, Truthful Startup Restoration**: As soon as restored windows are visible, Chau7 begins bounded background hydration of tab identity and persisted scrollback instead of waiting for every renderer callback. Startup telemetry records only real presented frames—its five-second synthetic live-frame fallback has been removed—and the eight-second deadline now ends telemetry only. Deferred payloads are consumed transactionally after a matching tab exists, while the immediately previous tab remains warm under memory pressure for an instant back-switch.
- **Expected Provider Event Log Noise**: Claude `session_start` hooks are now explicitly recognized as confirmations of the runtime adoption that already recorded session startup, and deliberate raw/state-only notification adapter drops are trace-only after coalescing. Unsupported payloads and unexpected ingress drops remain info-level.
- **Leaner Terminal Render Sync**: The per-sync full-grid conversion loop no longer runs six `pow()` calls per glyph cell — the WCAG contrast rescue is a 256-entry table with a per-run memo, the ÷255 conversions are a table, and the row-tint lookup is hoisted out of the column loop. `TerminalCell` drops from stride 64 to 48 (SIMD members first), cutting every cell copy and triple-buffer allocation by 25%, and the cluster byte storage is owned per buffer instead of COW-shared, removing a ~10–20 KB allocation per sync at ~19 Hz.
- **Bounded Background Scanners**: UsageMonitor keeps an incremental cursor into the Codex rollout JSONL — an unchanged file costs one stat per 30 s tick instead of a full multi-MB read plus per-line JSON decode after a 14-directory walk — and the remote interactive-prompt scraper reads one bounded ~64 KB plain-text tail per waiting pane per refresh (shared across both detection sites) instead of flattening the entire ring up to twice. Scrollback-derived bookkeeping trackers cap at 5,000 entries instead of inheriting the full scrollback setting per tab, and CPU-fallback grid copies release while Metal owns presentation.

### Fixed

- **Interactive TUI Colors and Styled Replay**: Interactive shells no longer inherit automation-only `NO_COLOR` suppression from the app launcher; explicit launch overrides and shell startup preferences still win. Concurrent fragmented ANSI/UTF-8 output and saved-history replay are regression-tested for color, bold, underline, italics, and layout.
- **Newest Activity Preserved On Quit**: Recent input and output invalidate the cached termination snapshot even when tab layout, directory, and agent identity are unchanged, so the final autosave interval cannot hide fresh scrollback.
- **Ordered Shell Output and Scrollback**: PTY polling now serializes receive, parse, and publication across foreground/background consumers. Zero-timeout UI polls never wait behind another poll, and unread output survives later data and idle polls instead of being reordered or erased before delivery.
- **Restoration-Safe Unit Tests**: XCTest Application Support defaults to a process-specific temporary directory, preventing restore-test cleanup from deleting the production restore bundle. Explicit isolated homes still take precedence. File-monitor waits latch the first successful observation instead of intermittently failing during a legitimate watch handoff.
- **Terminal Input and First-Frame Freeze Recovery**: Asynchronous Metal frames now acknowledge only the terminal-output generation captured by their snapshot. Output arriving during preparation remains pending, prepared frames are re-armed for drawing, and redundant follow-up jobs retire without blocking later keystrokes. Focus retries remain scoped to the selected interactive pane, wait for window attachment/activation, and cancel after selection or editor-focus changes.
- **Blank Native Settings Window**: The system-managed Settings scene now renders the settings UI with the same navigation model as the custom window, instead of restoring an empty placeholder.
- **Strict Swift 6 Asynchronous Ownership**: Background and main-actor callbacks now declare their capture ownership explicitly, keeping release builds warning-free without changing session, renderer, or notification behavior.
- **Aethyme Delivery Pending-Input Compatibility**: Public builds retain partial MCP prompt input in the command-filtering buffer independently of PTY rendering. Delivery remains deferred while a fragment is staged and the buffer clears on submit, cancel, prompt loss, or tab closure, preventing review prompts from interleaving with unfinished input.
- **Self-Healing Stale Session Event Sources**: A foreign-directory event whose stamped tab no longer owns its AI session now gets one exact-session reconciliation attempt. If another tab owns that session the update is safely rerouted; otherwise the source is quarantined, repeated writes are rejected without repeated routing work or warning spam, and one bounded summary is emitted per minute until a valid ownership update clears the quarantine.
- **Provider Event Re-Adoption Loop**: Exact session attribution now rejects a routing record when the tab's live display belongs to another AI provider, and runtime conflict invalidation is a terminal outcome unless a different exact session match exists. Replayed stale Claude hooks can no longer invalidate and immediately re-adopt the same Codex-owned tab through session, stamped-tab, or directory fallback.
- **Event-Driven iPhone Background-Tab Streaming**: The one terminal selected on a foreground iPhone is now promoted from macOS's shared 1-second background PTY poll (which could back off to 8 seconds) to the same blocking event drain used by a locally visible terminal. The subscription follows phone tab switches and reconnects, is released when the phone enters approvals-only mode or disconnects, and never enables the hidden Mac view's renderer or invalidates its surrounding UI.
- **Independent Live iPhone Tab Streaming**: Chau7 Remote now treats the phone's selected tab as an explicit stream subscription instead of inheriting and driving macOS focus. The phone preserves any still-valid selection across tab inventories and reconnects, immediately re-subscribes after live inventory arrives, and can receive PTY output from a Mac-background session. Mac tab changes no longer replace that content or send redundant full snapshots, while correlation diagnostics identify the active, subscribed, and last-output tab without logging terminal text.
- **Evidence-Based Resume Provider Repair**: Restoration corrects a stale Claude/Codex provider only when the declared provider has no exact session artifact and the alternate provider has one for the same session ID and repository. Autosave retains the observed in-memory identity without filesystem scans; the restore boundary rebuilds the canonical resume command without guessing or replacing the session.
- **Authoritative Claude Identity Reconciliation**: Validated Claude hook and idle events now update provider, session ID, and identity source together. A matching Claude session can repair a stale Codex provider immediately, and the first validated event can hydrate an otherwise empty tab identity.
- **Outer-Agent Provider Ownership**: Process-tree detection now attributes a terminal to the nearest AI descendant of its shell. An outer Claude session that launches Codex as a child therefore remains a Claude tab instead of persisting the nested tool as its resumable provider.
- **Terminal Input Stays With The Foreground Window**: Hardware key events now reach a terminal only while Chau7 is active and the terminal's key window is on the active Space. AppKit's retained key-window and first-responder state can no longer send typing to a Chau7 PTY after another application comes to the foreground.
- **Peer-Confirmed iPhone Session Recovery**: Relaunching Chau7 Remote now starts a fresh crypto epoch even when the long-lived Mac helper keeps its relay socket. The helper accepts a changed nonce only from the trusted iPhone identity, retires the stale epoch without dropping cached terminal state, and reports readiness only after an encrypted confirmation round trip. The iPhone likewise keeps input and state requests queued until that confirmation arrives, so a locally derived key can no longer produce a false connected state followed by an indefinitely empty “Syncing tabs” screen.
- **Live-Following iPhone Terminal Viewport**: The rich iPhone renderer now forwards scroll offsets only during genuine touch tracking, dragging, or deceleration. Layout-driven `contentSize` callbacks can no longer pin Rust playback to old scrollback while new frames continue arriving; terminal-frame observation and its jump-to-latest control also live inside the renderer subtree so display-paced content no longer invalidates the surrounding tab and input chrome.
- **Independent Remote Inventory And Terminal Channels**: macOS now emits the tab inventory only when its semantic descriptors actually change, never couples a generic tab-model notification to a full terminal keyframe, and keeps activity and prompt publication on their own paths. The inventory gate is inactive while IPC is down and resets on disconnect, so reconnects still receive an immediate authoritative tab list instead of a stale empty state.
- **Lossless Split-Terminal Renderer Handoff**: Moving the window-shared Metal surface between split panes now uses a generation-gated two-phase commit. The incoming pane keeps its current CPU-backed frame visible and interactive until the GPU confirms the matching first Metal frame, while late completions from a previously focused pane are discarded instead of revealing stale or blank content.
- **Stable Split-Terminal Renderer Ownership**: Clicking between terminal splits now validates a delayed SwiftUI renderer claim against the split controller's live focused-pane ID before moving the window-shared Metal surface. A stale representable update can no longer steal the renderer back, blank the pane the user selected, or demote its keyboard event monitoring.
- **Arrow-Key Navigation In Interactive TUIs**: Chau7's shell-history monitor now yields Up/Down arrows whenever a known terminal UI or alternate-screen application owns input. Stale OSC 133 prompt markers can no longer swallow navigation in Claude Code dialogs such as `/permissions`, while normal shell prompt history remains unchanged.
- **Truthful Remote Helper Log Severity**: The Go helper's stderr stream is now classified line by line instead of being treated wholesale as warning output. Normal relay/IPC reconnect lifecycle is informational, the injected disabled `MallocStackLogging` notice is suppressed, and connection failures plus unknown stderr remain warnings; bounded escape-sequence sanitization also prevents raw helper output from polluting logs.
- **Stale AI Hook Attribution Quarantine**: Provider hook tab stamps and runtime mappings are now checked against the tab's current display-pane AI identity. Reusing a Claude tab for Codex invalidates the old Claude runtime binding once and drops subsequent foreign mutations before they reach the directory guard, while shell returns and same-provider restarts remain adoptable.
- **Durable iPhone Operational Diagnostics**: Chau7 Remote now reserves diagnostic history from high-volume input capture with a separate 2,000-entry sensitive-event ceiling that batch-trims to 1,500 before the global 8,000-entry cap. O(1) quota accounting keeps normal appends cheap, and a persisted foreground-continuity marker reports when the preceding launch ended without an observed background transition without claiming a confirmed crash.
- **Single-Flight iPhone Connection Recovery**: Chau7 Remote now coalesces competing launch, foreground, push, URL-action, and approval-delivery connection requests behind the active transport while preserving an explicit manual restart. Only one delayed reconnect may own the next attempt, preventing duplicate callbacks from racing through the exponential-backoff budget; structured diagnostics record trigger, transport generation, attempt, delay, and a privacy-safe failure class.
- **Remote Tabs Recover After A Mac App Crash**: The long-lived remote helper now replays its current ready/disconnected session status whenever the relaunched Chau7 app reconnects over local IPC. An already-encrypted iPhone session can no longer remain stranded with no Mac-side initial-state publication and an indefinitely empty tab inventory.
- **Reliable Terminal File And URL Links**: Cmd+click still opens exact absolute and relative file paths immediately, but a missing bare filename now searches the enclosing repository off the main thread, opens only a unique match, and visibly refuses ambiguous or missing results instead of silently resolving against the wrong directory. Repository fallback skips `.git`, `.build`, and `node_modules`; wrapped-line hit testing is covered through final-row padding. Detected URLs strip surplus trailing `)` characters while preserving balanced parentheses that belong to the URL.
- **Crash-Safe Codex Resume Recovery**: Autosave preserves a known Codex pane's in-memory identity without scanning rollout storage, including provider-only evidence when observation has not attached a session ID yet. Restart uses that provider evidence for scoped recovery; rejected, duplicate, foreign-project, and fully unidentified panes still fail closed, preventing shared-repository tabs from resuming the same transcript.
- **Tab Bar Disappearing After A Toolbar Rebuild**: The toolbar item that hosts the tab bar is sized again through `NSToolbarItem.minSize`/`maxSize`. Both are deprecated with no replacement that works for custom views — Auto Layout constraints drive the hosting view's internal layout, not the item viewer's allocation — so relying on constraints alone survived the toolbar built at window creation and then collapsed the item to 0x0 on every subsequent recreation, with `intrinsicContentSize` still reporting the correct size. The tab bar vanished and never returned, because the visibility watchdog's only remedy was the recreate that caused the collapse. Sizing is now applied before the hosting-view guard, so an unexpected or missing view no longer skips it.
- **Test-Run Log Isolation**: XCTest processes now default terminal captures and `Chau7.log` to a process-scoped temporary Library/Logs directory instead of appending test fixtures and expected warnings to the user's operational log. Explicit isolated-home and log-file overrides still win for integration tests.
- **OpenAI Responses Usage Accounting**: The local proxy now normalizes OpenAI Responses API request and response fields alongside Chat Completions, including `input_tokens`/`output_tokens`, cached and reasoning-token details, `max_output_tokens`, and nested `response.completed` SSE envelopes. Normal Codex traffic no longer falls through to size-based token estimates because its usage schema differs from Chat Completions.
- **Durable Operational Log Retention**: High-frequency cursor-mode, scroll-position, and no-op color reads no longer flood trace logs, PTY startup logging records only byte counts instead of terminal content, and five bounded archives retain older generations. Trace-enabled sessions preserve substantially deeper audit history without unbounded disk use or exposing startup transcript text.
- **Remote Push Plaintext Preservation**: The remote helper now encrypts a copy of each relay-bound frame instead of overwriting the local plaintext payload. Interactive prompts and notification events can therefore be decoded for APNs delivery after relay forwarding, eliminating the malformed-JSON drops that silently skipped mobile pushes.
- **Stable Alphabetical iPhone Tab Menu**: Chau7 Remote now alphabetizes tabs within each repository section using natural title ordering and a tab-ID tie-breaker. Activity-driven Mac ordering can continue updating in the background without reshuffling the open iOS menu or snapping its scroll position back to the beginning.
- **Truthful and Stable iPhone Remote Tab Inventory**: Chau7 Remote now distinguishes encrypted-session readiness from tab-inventory readiness, shows a syncing state until the first live or cached inventory arrives, and records that inventory's source and count. Duplicate and reorder-only tab frames no longer publish observable changes or refresh terminal output, so shell activity cannot rebuild an open picker.
- **Bounded and Classified Scrollback Cache I/O**: Per-tab scrollback queues now target one shared serial I/O lane, retaining tab-local ordering while preventing simultaneous full-buffer captures and compression from multiplying memory and disk pressure across many demotions. Failed verified writes identify out-of-space, permission, corrupt-data, or generic I/O classes; the ring remains resident on every failure.
- **Accurate Terminal Scan Congestion Diagnostics**: Dangerous-output highlighting still records its structured lag event under the compatible `scan` category, but warning logs now identify the measured value as `scan_queue_delay`. The timer measured main-queue scheduling congestion before any terminal rows were inspected; actual visible-row refresh cost remains separately captured by the dangerous-highlight feature profiler.
- **Scrollback Cache Reclamation on Highly Compressible Buffers**: The hidden-tab flush guessed decompression sizes (10×/20×/40× then give up), but terminal scrollback routinely compresses 50–200× — so precisely the largest buffers always failed verification, lost their disk cache, and kept their ring resident, turning memory pressure into a spike-then-reclaim-nothing loop. Cache payload v2 embeds content kind, uncompressed size, and CRC32 for exact-size single-pass decode and checksum verification (replacing a full byte round-trip compare that held four copies at once), writes atomically, and keeps v1/legacy caches readable with a raised legacy growth ceiling.
- **Scrollback Restore Fidelity**: Replaying a flushed tab prepended the stale on-screen rows Alacritty's ESC[2J pushes into history, grew one blank line per flush/reload cycle from trailing viewport terminators, and staircased every line while dropping all color because the flush captured bare-LF plain text. The flush now uses the CRLF/SGR ANSI capture, replay clears saved lines in the correct order and trims trailing blank-row terminators, and legacy plain-text caches are CRLF-normalized before parser injection. Reload decisions follow flush-time records instead of the promotion-time TUI flag, which could flip between demotion and promotion and either replay into a live TUI or strand a shrunk ring with an orphaned cache.
- **Alternate-Screen Scrollback Shrink No-Op**: `set_scrollback_size` targeted the active grid, and while a TUI held the alternate screen the primary grid — owner of all scrollback history — is swapped into a private field, so shrinking an agent tab's ring silently released nothing. Shrinking now routes through Alacritty's alt-screen-aware config path and always reaches the primary grid's history.
- **Tab-Bar Preference Updates Leave SwiftUI's Render Pass**: Geometry and rendered-count preference callbacks now coalesce by channel onto the next main-loop turn before mutating local or overlay-model state. Restoring several windows no longer produces a launch burst of “Modifying state during view update” violations, while the newest measurement still drives hit testing and first-presentation recovery.
- **Modern Toolbar Item Sizing**: The tab bar's custom AppKit hosting view now relies on intrinsic content size and explicit Auto Layout constraints instead of writing deprecated `NSToolbarItem.minSize/maxSize` properties through KVC. This removes AppKit's repeated clipping faults without changing the existing first-reveal recovery path.
- **Robust Anthropic SSE Usage Accounting**: Streaming usage parsing now accepts the optional whitespace permitted after an SSE `data:` field, tolerates CRLF framing, and extracts authoritative Anthropic usage even when a compatible gateway rewrites the event type. Missing-usage fallbacks emit one immediate diagnostic followed by per-provider/endpoint five-minute summaries with an estimated-call ratio, replacing the per-request warning flood that compacted away launch evidence.
- **Restored Window Tab Bar First-Presentation Recovery**: Every restored window is created and laid out while ordered out behind the splash, but the stale-toolbar recovery path previously required the window to have been shown once already. A secondary window could therefore launch with a healthy tab model and an uncomposited tab-bar hosting view until fullscreen recreated its toolbar. Hidden-to-visible presentation now rebuilds the toolbar on the first reveal as well as later hide/show cycles, while focus-only transitions remain untouched.
- **Age-Independent Codex Resume Restoration**: Exact persisted Codex session IDs now search the complete dated rollout archive instead of sharing the 14-day window used for directory-based guessing. Valid older sessions therefore retain their `codex resume <id>` command across rebuilds, while heuristic candidate discovery remains bounded and missing rollouts still fail closed.
- **One APNs Provider Token Owner Per Signing Key**: The relay now routes every paired-device session through one globally addressed token-broker Durable Object per Apple signing key. Persisting a token inside each device session survived eviction but still allowed different devices to mint competing provider tokens; APNs applies `TooManyProviderTokenUpdates` across the shared key. The broker serializes refreshes, persists the shared token, and arms a durable 20-minute backoff when APNs reports an over-frequent update so failed pushes remain retryable instead of provoking another mint.
- **API Call Records Survive a Locked Database**: Writes that lose SQLite's WAL write lock are now retried with backoff instead of being logged and discarded. `busy_timeout` already makes contending writers wait, so reaching `SQLITE_BUSY` meant the lock was held for the full timeout — most plausibly a checkpoint on a database grown to hundreds of megabytes — and the API call vanished from every analytics surface with nothing downstream able to tell it was missing. Non-transient errors (constraint violations, disk full) still fail immediately, and an exhausted retry budget now logs an explicit dropped-record warning naming the provider and endpoint.
- **Token Estimation Restricted to Billable Endpoints**: The proxy no longer estimates tokens or cost for endpoints that return no model output. Estimation previously ran on every successful response, so a `/v1/models` catalog listing — which Codex polls every few seconds, and whose ~360 KB body carries no usage to extract — was booked at roughly 90,000 output tokens per call. Over 24 hours that accounted for 99.8% of recorded output tokens and most of the reported spend, and produced 97% of all log output as extraction warnings. Endpoint classification is an allowlist, so an unrecognized route records no usage instead of inventing some.
- **Audited Cloudflare Toolchain**: Issues and Relay Workers now use Wrangler 4.122.0 with compatible Workers types, clearing the vulnerable Miniflare/Undici dependency chain while preserving tests, typechecks, and dry-run builds.
- **Deterministic Monitor Lifecycle Tests**: Process-resource timer lifecycle regressions now inject an immediate snapshot provider instead of depending on a contended `/bin/ps` subprocess during the 4,000-test suite.
- **Stack-Wide Validation Conformance**: Committed Swift sources and tests now conform to the active formatter and linter policies, including explicit optional flattening in repository analytics and safe test-fixture guards.
- **Reliable Concurrent Proxy Writes**: SQLite busy-timeout configuration now applies to every pooled database connection, and the concurrency regression requires every API-call write to persist while reporting individual failures.
- **Deterministic Quality-Runner Environment Tests**: Dirty-worktree policy tests now isolate and restore their environment override, so running the suite with an explicit dirty-tree acknowledgement cannot invert the fail-closed regression. Shell wrapper fixtures also conform to the repository formatter.
- **Complete Tab-Group Drag Footprint**: Group insertion thresholds and neighbor displacement now include the repository label and its spacing, matching the full AppKit snapshot instead of measuring only member tabs.
- **Tab-Group Drag Lifecycle Hardening**: Attached-view regressions cover snapshot installation, native-cadence edge scrolling, final transaction handoff, and teardown after view detachment. A mid-drag tab identity change now cancels instead of applying stale geometry.
- **Display-Linked Tab-Group Dragging**: AppKit now samples the pointer, moves the group snapshot, and performs edge autoscroll on the tab strip's native display link. The former 20 Hz task loop and its duplicated pointer/scroll state are removed.
- **AppKit Tab-Group Drag Snapshot**: Repository-group drags now move one layer-backed snapshot while the SwiftUI originals remain as an invisible, stable placeholder. Per-pointer SwiftUI layout churn no longer drives the dragged group's presentation.
- **Deterministic Tab-Group Drag Transactions**: Repository-group drags now share one pure transaction model for pointer movement, edge-scroll compensation, insertion slots, and stable-placeholder displacement, preventing preview and final reorder geometry from drifting apart.
- **Tab-Group Drag Edge Autoscroll**: Holding a repository-group drag near either visible edge of an overflowing tab bar now scrolls the bar continuously, with speed ramping toward the edge. The exact applied scroll distance is folded into reorder hit-testing, so a group can reach the true first or last slot without jumping away from the pointer.
- **Crash-Consistent Restore Source Publication**: Autosave now makes the full sidecar bundle durable before publishing the scrollback-stripped UserDefaults index, with the index token written last as its commit marker. Bundle manifests retain the previous index token, allowing launch to recover a bundle committed immediately before an interrupted index publication without mistaking an unrelated stale bundle for current state.
- **Restored Terminal ANSI Colors**: The Rust terminal now receives the selected 16-color palette before persisted ANSI scrollback is replayed through its VTE parser. Restored shells and TUIs no longer materialize their first grid with fallback grayscale colors and then persist that degraded grid on the next autosave.
- **Bounded Transcript Eviction Cost**: Per-tab PTY transcript capture now evicts whole chunks from a bounded queue instead of rebuilding the entire retained 10 MB buffer whenever new output arrives at capacity. Long-running background AI tabs keep the same command-boundary and tail semantics without repeatedly copying the full transcript on the main thread.
- **Deterministic Missing-File Watch Handoffs**: Parent-directory recreation events now schedule one bounded delayed target rearm when a nested directory tree is still being assembled. Rapid multi-level creation can no longer strand a monitor between parent and target watches, while repeated start/stop cycles release every registry subscription without restoring permanent polling.
- **Restored TUI Preservation and Redraw**: Restored Claude and Codex sessions now protect their live terminal state from flattened scrollback compaction using canonical provider and lifecycle metadata while process-tree detection catches up. Transient process-tree misses no longer clear that protection while authoritative lifecycle evidence remains active, and a TUI identity that arrives after its view is already visible triggers the coalesced `SIGWINCH` redraw, closing the timing gaps that previously truncated history or left content malformed until a manual pane resize.
- **Transparent Long-Running Provider Streams**: The local analytics proxy no longer terminates active Claude or other provider requests at a five-minute total/write deadline, and it flushes every SSE chunk immediately so provider events and keepalives cannot remain trapped in Go's response buffer. Requests now remain open until completion or originating-client cancellation, while request-read and idle-connection protections remain bounded.
- **Canonical Completion Highlight Fallback**: Completion events whose producer spelling has no direct presentation row now resolve styling through the canonical semantic trigger. Low-confidence Codex questions and other completed aliases reliably receive the non-interactive success highlight instead of losing visual completion state.
- **Fresh Codex Rollout Discovery Retries**: A global rollout-index miss now refreshes on the next lookup instead of remaining cached forever. Codex feedback monitoring can attach when the rollout file appears after the first discovery attempt, while SQLite and current-day paths remain fast.
- **Turn-Aware AI Event Reconciliation**: Terminal session state is no longer permanent across a long-lived provider session. A short coalescing window rejects lagging same-turn heuristics, while a later interactive observation reopens the next turn when Codex omits explicit start lifecycle events.
- **DND-Independent Tab Attention**: Focus modes now suppress intrusive notification channels while retaining configured or default tab styling. Explicitly disabled rules remain disabled, so DND no longer hides durable in-app state or overrides user intent.
- **Canonical Notification Semantic Precedence**: Provider adapters now retain native event types only as provenance while the canonical trigger type owns downstream behavior. A Codex `agent-turn-complete` reclassified as `waiting_input` therefore asserts interactive tab attention instead of being reinterpreted as a finished turn during delivery.
- **Mature Latency Warning Signals**: Terminal latency spikes remain recorded in the structured lag timeline, but warning logs now require at least twenty samples plus either a threshold-crossing p95 or a single event at three times the threshold. Startup samples and isolated 123–238 ms outliers no longer crowd the operational warning stream.
- **Expected Event Log Severity**: Routine multiline-paste interception and idempotent persistent-style cleanup for an already-closed tab now log at info/debug instead of warning. Actual dangerous-command confirmation, blocking, homoglyph detection, and cleanup failures retain warning or error severity.
- **Provider Status Outage Backoff**: A failed provider-health round now emits one bounded summary instead of four full transport errors, classifies offline/timeout/DNS/connection-loss failures, and exponentially backs off all-provider outages from one to fifteen minutes. Successful or partial rounds reset the outage backoff while preserving fresh snapshots.
- **PTY Startup Activity Detection**: The shell-startup watchdog now treats metadata-only PTY events such as OSC-7 directory updates as proof that the shell is responsive. Event, background, and synchronous drain paths all cancel the five-second warning on their first terminal event, eliminating false “shell may be hung” reports when control sequences are consumed before raw output capture.
- **Approval Timeout Isolation**: Runtime approval timers are now bound to the exact approval ID that created them, so a late callback cannot expire or cancel a newer request. An expired approval fails only its owning turn and recovers the session to ready; separate unanswered approvals no longer accumulate into a session-wide failure, and timeout logs include approval, turn, and tab correlation IDs.
- **Owned Terminal Shutdown Escalation**: Graceful shell shutdown now captures the original process start identity and revalidates that identity, its direct app parent, and non-zombie state before every SIGINT/SIGTERM/SIGKILL stage. A recycled PID, reparented process, already-reaped shell, or permission failure can no longer fall through to an unsafe direct-PID signal.
- **Single-Instance and Socket Ownership**: Chau7 now acquires a process-lifetime application lock before restoring tabs, activates the existing app when a duplicate launch is attempted, and refuses unsafe startup when ownership cannot be established. Unix socket listeners remember the filesystem identity they bound and remove the socket path only while it is still theirs, so a terminating stale process cannot unlink a replacement MCP or scripting listener.
- **TUI History and Redraw After Suspension**: Hiding a live Claude/Codex-style TUI under memory pressure no longer shrinks its uncached scrollback ring to 50 lines. The ring stays resident because flattened replay cannot safely reconstruct alternate-screen state, and dormant-to-visible TUI transitions now receive a coalesced `SIGWINCH` redraw so pane selection no longer requires a manual resize to repair the display.
- **Precise Resume Injection Logging**: Restore diagnostics now say that a resume command was injected into the terminal instead of implying that the resumed provider session itself was already delivered or running.
- **Codex Resume Rollout Validation**: UUID-shaped Codex identities now require a matching local rollout before autosave or restore can trust them, preventing obsolete resume commands from surviving another relaunch. Opaque legacy IDs remain compatible, resolver caches are scoped to the effective Codex sessions root, and rejected Codex diagnostics use the same per-provider identity deduplication as Claude.
- **Codex Resume Identity Reconciliation**: Exact-tab authoritative Codex hook events can now replace a stale restored session identity after a checkout moves, but only when the local rollout corroborates the new session and directory and no other live pane owns that session.
- **Freshly Built Bundled Proxy**: The macOS app build now compiles `chau7-proxy` instead of copying whatever artifact was last left in `build/darwin`. A stale bundled proxy predating path-based correlation forwarded the `/_chau7/project/<token>/v1` prefix verbatim to the upstream provider, so Codex received a 404 for every request; the two halves are individually correct and only wrong when paired, which nothing else catches before runtime.
- **Owner-Scoped File Watch Disposal**: Closing a text-editor pane now cancels its autosave work and file monitor even if another reference retains the editor model. Disposal invalidates in-flight loads so late completions cannot recreate a watch, while preserving editor content and dirty state; app and history-monitor destruction also explicitly stops owned tailers and timers.
- **Bounded Missing-File Recovery**: File monitors and JSONL tailers now use a shared exponential-backoff policy for the short atomic-replacement window, then stop timer-driven retries and watch the nearest existing parent directory for recreation. Canonical paths share one underlying filesystem source, parent-watch handoffs recheck the target to avoid missed creations, and deleted parent directories can recover without permanent one- or five-second polling.
- **Claude Resume Rejection Warning Deduplication**: Missing-transcript warnings are emitted once per canonical Claude session-and-directory identity, even when command-derived and field-derived candidates or later autosaves encounter the same rejected state again. Distinct rejected identities remain independently visible.
- **Rejected Claude Resume State Stays Cleared**: Autosave now rebuilds fallback resume commands only from provider/session metadata that passed restore validation. A raw `claude --resume` command whose transcript was rejected can no longer reappear on the next save cycle; valid Claude and Codex identities continue through their canonical command builders.
- **Terminal Background-Work Attribution**: Chau7 now aggregates `getLastOutput`, grid snapshots, cursor-mode reads, full/tail buffer captures, and terminal-state processing by render phase, visibility, and caller. Thirty-second summaries report invocation count, bytes processed, total duration, main-thread duration, and maximum latency without emitting a trace line for every poll; persistence captures distinguish session snapshots, idle scrollback flushes, and hidden-phase flushes.
- **Lower-Cost Background Terminal Draining**: The shared utility drain now consumes cursor state, raw output, shell events, and other backend values while it owns the terminal poll lock off-main, then publishes an immutable snapshot for AppKit-side mutations and callbacks. Drain-only tabs no longer request CPU/Metal presentation grids or visible-buffer callbacks, ordinary output avoids inline-image string decoding unless it contains the image marker, and repeated idle/hidden scrollback transitions reuse the already-verified cache instead of capturing the full buffer again. Backend trace lines are throttled per terminal so invisible work remains diagnosable without becoming work itself.
- **Claude Subscription Gateway Compatibility**: Chau7 now appends its correlation metadata to existing `ANTHROPIC_CUSTOM_HEADERS` after the user's shell configuration loads instead of replacing organization or gateway headers. When proxy routing is active it keeps Claude's MCP tool search enabled by default, while preserving an explicit user `ENABLE_TOOL_SEARCH` preference; subscription credentials remain untouched and continue through the proxy's normal authorization-header forwarding.
- **Subscription-Safe Codex Proxy Routing**: Chau7 now invokes Codex through its supported `openai_base_url` configuration key instead of the ignored `OPENAI_BASE_URL` environment variable, while retaining Codex's built-in OpenAI provider and ChatGPT subscription authentication. The per-process wrapper supplies Chau7's local proxy certificate, combines it with an existing user CA bundle, resolves the real Codex executable without recursion, and falls back to direct Codex when proxy trust is unavailable. ChatGPT bearer tokens route to the Codex subscription backend for both HTTPS and WebSocket requests; WebSocket forwarding preserves authorization and negotiation headers while consuming Chau7's private correlation metadata locally.
- **Indexed Repository Proxy Summaries**: Repository proxy totals, providers, cost, tokens, and last-call time now come from one indexed aggregate while holding the Swift database lock once. Repositories with no attributed calls return immediately without running the hourly trend query, and populated summaries reuse the same connection instead of repeating provider and overall-stat reads.
- **Reliable Proxy Repository Attribution**: Claude launches now use its supported newline-delimited `ANTHROPIC_CUSTOM_HEADERS`, while Codex carries a URL-safe encoded project path through a proxy-only route segment that is removed before upstream forwarding. The proxy persists the exact repository path, installs a `(project_path, timestamp)` index on fresh and existing databases without backfilling unknowable history, and periodically reports the attributed/unattributed ratio for newly stored calls.
- **Stable Equal-Timestamp Latency Reads**: Provider latency reads now preserve SQLite's `ingest_seq` order when timestamps collide instead of re-sorting by sample UUID, and statement-preparation failures report the SQLite error at most once per minute rather than silently returning an empty chart.
- **Telemetry Latency Schema Repair**: Telemetry schema v5 adds the missing `ingest_seq` column and index to `provider_latency_samples`, then atomically rebuilds all four shared-counter triggers so upgraded v4 databases use the same deterministic sequence as fresh installs. Failed DDL rolls back without claiming v5, and later launches can retry safely.
- **Database-Free Tab Hover Cards**: SwiftUI hover-card rendering no longer synchronously queries telemetry, history, proxy analytics, or SQLite. Repo rows consume the shared last-known repository snapshot, completed-run and tool summaries load on a utility queue with generation-checked publication, active runs remain an in-memory lookup, and debug builds assert if aggregate repo stats regress onto the main thread.
- **Repository Stats Refresh Cache**: Per-repository analytics now refresh through the shared `RepositoryModel` on a dedicated utility queue with a 30-second TTL, in-flight request coalescing, stale-while-revalidate snapshots, and explicit dirty invalidation. A generation guard preserves invalidations that arrive while SQLite is still assembling an older snapshot, and failed refreshes keep the last-known values instead of blanking the UI.
- **Existing Tabs Can Be Adopted for MCP Control**: MCP clients can now request control of a user-opened tab through `tab_request_control`, which always presents a Chau7-owned local confirmation before enabling terminal mutations; `tab_release_control` revokes that access without closing the tab and clears any staged MCP input. MCP-facing `tab_status` and `tab_wait_ready` now combine terminal readiness with mutation authority, so user tabs report `mcp_control_required` instead of advertising executable readiness that subsequent input calls would reject. The underlying terminal-only facts remain available as `terminal_can_accept_exec` and `terminal_ready_for_exec` for diagnostics.
- **Outcome Tab Highlights No Longer Expire Before They Are Viewed**: Default green completion/dev-server-ready and red failure borders no longer schedule 30/60-second auto-clear timers. They remain on background tabs until the user selects the tab, which is the acknowledgement event Chau7 already uses for non-persistent styles. Approval/feedback borders remain persistent until resolution, and explicit user-configured timeouts are preserved. One-time migrations update only the literal old 60-second failure defaults in per-provider and grouped notification bindings.
- **Codex Feedback Prompt Detection**: Chau7 now tails the active Codex rollout and turns structured `request_user_input` calls into authoritative waiting-input state, tab attention, and notifications, then clears that state when the matching tool result arrives. Rollout discovery retries off the main thread, catch-up reconstructs unresolved calls without replaying resolved ones, and immediate Default-mode tool rejection is debounced away. When Codex cannot emit a structured request and instead ends a turn with an explicit choice or confirmation request, the existing completion event is conservatively reclassified as heuristic waiting-input rather than a false completion.
- **Codex MCP Protocol Compatibility**: The embedded MCP server now explicitly supports and echoes the finalized `2025-06-18` revision requested by Codex v0.146.0, alongside `2025-11-25` and `2024-11-05`. Compatibility lives in one tested policy instead of a session-local string list, and unknown revisions still fail closed with the exact supported set rather than being accepted silently.
- **Explicit and Correct Split-Pane Closing**: Terminal splits now expose the same accessible close control as side panes whenever a sibling can survive, so closing a shell pane no longer requires guessing between the tab-level `Cmd+W` action and the dedicated `Ctrl+Cmd+W` pane command. Pane action enablement counts every leaf kind instead of only terminal sessions, fixing mixed terminal/editor/repository layouts. Split and close operations also emit correlated tab, pane, direction, count, and focus breadcrumbs for future incident diagnosis.
- **Split Terminal Rendering and Focus Ownership**: Opening or focusing a terminal split no longer lets every visible terminal claim the window-shared Metal renderer. SwiftUI construction and imperative refreshes now share one focused-pane interaction policy, renderer handoff preserves the previous pane's visible lifecycle and immediately seeds its CPU fallback, and AppKit first-responder changes update the split controller directly instead of depending on a SwiftUI tap gesture. This prevents the sibling terminal from turning grey and keeps close/focus actions pointed at the pane the user actually selected.
- **Dismissed Remote Prompts Stay Dismissed**: Prompt suppression on the phone expired after 20 seconds, so dismissing a card only hid it until the Mac's next authoritative list still carried it. That safety net assumes prompts are transient, which is false for the restored-tab resume prefill — its state clears only when the prefilled line actually runs, so a restored tab left alone re-served the identical card every 20 seconds indefinitely. Suppression now lifts on the one signal that carries information: the Mac dropping the prompt from its list, meaning the terminal advanced and a later prompt with that id is a new occurrence. The tab's own waiting/approval status still shows the session is blocked, so a mistaken dismissal remains recoverable. Relatedly, the 1-second prompt recheck is now armed only for prompts answered by moving a selection cursor, rather than for any live prompt, so an unrun resume prefill no longer pins the Mac at 1 Hz re-projecting a card that has no cursor to track.
- **Multi-Select Flag Reached The Phone**: `withComposedPushText()` rebuilt each interactive prompt to attach its formatted push title and subtitle but never carried `isMultiSelect` through, and every prompt is composed by that method on its way to the wire — so the flag was dropped for all of them and the iPhone's checkbox UI for multi-select AskUserQuestion cards could never arm. Silent by construction, since composition is otherwise purely additive.
- **Remote Approval Prompts Are Answerable**: A tool's own permission gate (Claude Code's "Do you want to proceed?") now reaches the iPhone as a tappable card instead of an unactionable "needs approval" badge, closing two independent defects. The prompt surface only built cards for sessions in `.waitingForInput`, but a permission gate is classified `.approvalRequired` — the strictly more urgent status — so exactly the prompts most worth answering remotely were the ones structurally excluded; that status is only a cheap pre-filter keeping snapshot capture off the hot path, and the live re-scrape below it remains the arbiter, so a sticky or stale status costs a wasted scrape rather than a phantom card. Separately, numbered menus were always answered with the row digit, which cursor-driven TUIs swallow before the trailing Enter confirms whatever row was already highlighted — tapping "No" silently answered "Yes". Options on a menu with a detected cursor glyph now navigate with arrow presses plus Enter (converted to semantic KEY_INPUT presses on iOS), while menus rendered without a glyph, such as Codex's, keep their digit responses unchanged. The keyword detection pass also now records the cursor row it previously scanned past and discarded.
- **Wait-Pattern Matcher Thrash**: The approval and waiting pattern lists no longer share a single `RustPatternMatcher` instance. Each instance caches exactly one compiled pattern handle and rebuilds it when the list changes, so querying both lists per output chunk freed and rebuilt the automaton on every call — on the PTY hot path, for every session, all serialized through one lock. Behaviour is unchanged; both lists now keep a warm handle.
- **Claude Cross-Repo CWD Tracking**: Live Claude hook and idle events now let a matching Claude session move its Chau7 tab from the launch repo to a different repo, so path display, snippet context, and auto repo grouping follow project switches performed inside Claude's TUI. The foreign-cwd guard still refuses untrusted or mismatched session events to avoid stale hook logs relabeling unrelated tabs.
- **Duplicate Shortcut Dispatch**: Shipped menu-owned shortcuts now stay on the macOS menu/responder-chain path before custom keybinding dispatch runs, preventing actions such as paste, new tab, tab selection, pane splits, zoom, find, and diagnostics from firing twice when both the menu system and the local key monitor observe the same key equivalent. Non-default custom keybindings still run through the monitor.
- **MCP Surface Hardening**: A full audit of the embedded MCP server closed a command-filter bypass and tightened the local trust surface. `tab_send_input` staged without a trailing newline is no longer auto-allowed and then executed via a separate `tab_press_key`/`tab_submit_prompt` Enter — staged shell-prompt input now accumulates per tab and every submitted command line runs through the allowlist/approval/Protect-Chau7 filter before it reaches the PTY (off a shell prompt input stays raw passthrough, so `agent_launch` prompt hand-off and interactive TUIs are unaffected). The mutating tab tools (`tab_exec`, `tab_send_input`, `tab_press_key`, `tab_submit_prompt`, `tab_close`) now reject tabs the agent didn't create, so a raw tab UUID can no longer drive or close the user's own terminals; read-only tools stay cross-window. The MCP socket caps concurrent client connections (32) and bounds each request line (8 MiB) to prevent a same-user OOM/DoS. Hygiene: the `repo_get_events` limit cap is unified at the documented 50 across the MCP tool and scripting transports, `jsonError` builds via JSONSerialization so control characters escape correctly, and the app-internal `runtime_*` service's stale "MCP tool" doc comment is corrected. Default `mcpPermissionMode` stays `.allowAll`, so the filter changes are a no-op out of the box and only take effect for users who harden to `.allowlist`/`.askUnlisted` (and for the always-on Protect-Chau7 self-protection).
- **Codex MCP Auto-Registration Repair**: Chau7's Codex config migration now rewrites stale multi-line `args = [...]` arrays when healing `[mcp_servers.chau7]`, so old `sh -c "$HOME/.chau7/bin/chau7-mcp-bridge"` entries cannot leave invalid TOML or keep Codex launching through a shell wrapper. The repair preserves existing per-tool approval subsections such as `tab_close`, escapes bridge paths as TOML strings, and detects real section headers instead of commented text.
- **Completed-Turn Tab Stays Green, Not Orange**: A finished Claude turn now styles its tab with the green success preset — non-persistent, auto-clearing, and suppressed the moment the tab is viewed — instead of the orange, persistent "waiting" style it was incorrectly reusing. Two root causes: the turn-completion fallback synthesized a `waiting_input` event instead of `task_finished`, and the shared `finished` trigger row used the `waiting` style preset. The PTY wait/approval heuristic also now matches only the trailing output region, so a reply that merely contains a trigger word ("Proceed?", "[y/N]") no longer flips a completed turn to waiting-for-input. The local terminal status still reflects an on-screen prompt for authoritative providers, but that never drives tab styling and never emits a duplicate notification.

### Changed

- **Menu Bar Command Center Simplification**: The status item now presents a single command-center model instead of a mixed AppKit/SwiftUI file, with a hero status that prioritizes approval-required sessions, a capped action list across all live overlay windows, pinned snippet insertion with clipboard fallback, canonical notification timeline formatting behind disclosure, and settings buttons that deep-link into the right settings context. Badge/icon presentation is pure and tested, while AppKit mutation stays in the status-bar controller.
- **Repo-Grouped iPhone Tab Menu**: The Chau7 Remote tab dropdown groups tabs under their repo name as section titles (rendered smaller and secondary by the system menu), preserving the Mac's tab order within each group, with repo-less tabs under "Other" at the end. Groups are ordered by repo name rather than by first appearance in the tab list, so an activity update that moves one tab can no longer reshuffle every group while the menu is open under the user's finger.
- **Remote Sends Always Submit**: Two traced failure modes where phone input landed in the composer but never executed are closed. Codex submits (remote, automation, and explicit submit plans) now press the Enter key instead of writing a raw LF — current Codex TUIs parse 0x0A as Ctrl-J, so the old rawNewline submit silently did nothing. And the iOS "Append Newline" toggle is gone: with it off, every send was an inert text drop; Send now always carries the submit terminator, with the deliberate menu-digit suppression as the only exception.
- **iPhone Control Key Row Layout**: The terminal control keys (esc, Return, tab, arrows) are one in-flow row above the input bar with the keyboard up or down — the keyboard-accessory copy that rendered over the input space is gone — and the keyboard button is now authoritative: it always hides or shows the row, dismissing an auto-surfaced row for the current waiting episode without permanently unpinning it.
- **Reliable Remote Input Delivery**: Three fixes make phone-to-tab sends land every time. Remote submit Enters now schedule into their own work-item pool, so a restore-prefill auto-submit, MCP automation, or a second rapid phone send can no longer cancel them (the cause of "text printed but never executed"). Submitted phone sends kill the input line (^U) before inserting the body, so a message replaces a pending resume prefill or stale draft instead of concatenating into a corrupt command — while a bare Enter deliberately confirms whatever is on the line. And a restored tab holding an unconfirmed `claude --resume` prefill now surfaces on the iPhone as a Run/Clear card instead of being invisible, retiring automatically once the line runs, is replaced, or is discarded with ^U/^C from either input path.
- **Remote Menu Interaction Refinements**: Waiting-pattern detection now matches ANSI-stripped output, so themed menu rows can't hide the "❯ 1." trigger behind color codes. ExitPlanMode plan reviews flip the tab to waiting-input the moment the hook fires (plan excerpt carried; the on-screen approval menu stays the card source since its labels aren't in tool_input). Multi-select AskUserQuestion cards on iPhone render checkbox rows — taps toggle live in the terminal and a Submit button confirms with Enter — via a new additive multi_select wire flag mirrored in the Go agent. Arrow-navigation prompt responses ride the KEY_INPUT frame when the Mac supports it, gaining application-cursor-mode correctness.
- **Semantic Remote Key Presses**: A new KEY_INPUT wire frame (0x24) carries semantic key presses (enter, escape, arrows, control combos) from the iPhone instead of raw escape text, so the Mac's terminal key encoder resolves application-cursor mode (DECCKM) and modifier combos exactly like locally-typed keys — full-screen TUIs that flip cursor modes now receive correct sequences. The Mac advertises the capability in its tab list; the phone falls back to escape text against older Macs, and the Go agent forwards the frame like INPUT (encrypted-required, opaque). A trailing Enter after navigation keys is delayed 60ms so the TUI re-renders the selection before confirming.
- **Structured AskUserQuestion Prompts**: Claude Code's AskUserQuestion now surfaces on the iPhone with the exact question and option labels, captured structurally from the PreToolUse hook (tool_input, 16 KB-capped, allowlisted tools only) instead of scraping the TUI. Structured cards bypass the waiting-status gate, suppress the scraped card for the same tab, answer with a bare digit (no stray Enter on the next screen), and clear the moment the question is answered from any surface via PostToolUse — with Stop/SessionEnd and a 60-minute TTL as backstops. Single-question payloads only in v1; the scrape path covers the rest, including when hooks are disabled.
- **Menu Waiting-Status Gating**: Sessions now flip to waiting-for-input when a cursor-marked selection menu ("❯ 1.") renders, so keyword-less agent questions reach the structural prompt detector and surface on the iPhone. While prompt cards are live, a 1-second recheck keeps arrow-navigation responses tracking the on-screen menu cursor; the recheck stops when the prompts clear or the phone disconnects.
- **Structural Prompt Detection**: Interactive prompt detection no longer requires hardcoded prompt keywords. A structural pass recognizes selection menus by shape — a cursor-glyph-marked (❯ › ▸) block of option rows at the snapshot tail — so agent-authored questions (e.g. Claude Code's AskUserQuestion) now surface as tappable prompt cards on the iPhone. Numbered menus keep digit responses and track which row the cursor is on; arrow-only menus synthesize arrow-key navigation responses, conservatively gated on aligned rows and a question/menu-title header.
- **iPhone Menu Key Driving**: The Chau7 Remote terminal tab can now drive TUI selection menus. The control key row gains Return and Shift-Tab keys, auto-surfaces when the active tab has a pending interactive prompt or reports waiting-input/approval-required activity, and digit sends that answer a pending menu drop their trailing Enter so the delayed submit can no longer act on whatever the TUI renders next.
- **App Menu Command Surface**: The macOS menu bar now mirrors the real app command surface more closely: About is Chau7-native, Open Location is exposed, diagnostics moved under Window, Help gained release notes and acknowledgments, unavailable tab/pane/terminal actions disable themselves, Select Tab reflects the active window, command-palette entries and localized labels were filled in, and shortcut conflicts were tightened.
- **CTO Executable Optimization**: Context Token Optimization now safely optimizes the high-savings command tail — `git`, `cargo`, `swift`, `go`, and `curl` — through a hardened wrapper path that resolves the real binary at runtime (honoring venv/nvm/rustup), gates each command to idempotent read subcommands (so mutations like `git commit` and `cargo publish` pass straight through with a single exec), bypasses interactive callers, and is protected from recursion by a sentinel plus a hardened PATH strip. Interpreters (`python`, `node`, …) remain deferred. The no-op exec-only wrappers (`head`/`tail`/`wc`) were removed.
- **CTO Wrapper PATH Precedence**: The zsh/bash/fish shell integration re-asserts the CTO wrapper directory at the front of `PATH` after the user's rc files run (e.g. `brew shellenv`), so Homebrew-installed commands (`git`, `go`, `rg`) are actually shadowed rather than silently escaping optimization.
- **CTO Savings Reporting**: The token-savings panel now shows a rolling 7-day window (average savings and response time) alongside a lifetime tokens-saved total, so current performance is not masked by the cumulative all-time average, and per-session command activity is derived from the command log independently of the optimizer binary.
- **Diagnostics Table Alignment**: Diagnostics Perf, Usage Monitor, and Debug Console analytics tables now share fixed-width numeric columns, monospaced values, consistent headers, and cache-aware token columns so performance and usage rows line up cleanly while remaining compact.
- **Usage Analytics Loading**: Usage analytics dashboards now coalesce overlapping refreshes, keep proxy analytics database reads off the main thread, and show model-level proxy cost rows so expensive model choices are visible without freezing the app.
- **Usage Analytics Dashboard Semantics**: Usage Monitor and Debug Console analytics now keep cache-write, cache-read, uncategorized-cache, output, and reasoning token buckets visible instead of collapsing recent run traffic into one ambiguous token number. Debug analytics refreshes always run off the main thread, coalesces overlapping refreshes, and includes model-level proxy cost rows so model cost differences are visible in the dashboard.
- **Regional Usage Number Formatting**: Usage, analytics, and cost displays now respect a configurable regional number format (French by default, plus European and US choices) independent of app language. The setting is surfaced in AI Workflows settings and the usage dashboards, and precise small-cost currency formatting no longer leaks extra decimals into later normal currency values.
- **Claude Tab Identity Before Notification Filtering**: Raw Claude hook events such as `session_start`, `tool_start`, and `tool_complete` now hydrate the owning tab's AI identity before notification ingress decides whether the event is user-facing. This keeps a Chau7 tab from staying labeled "Shell" until a later `waiting_input`/permission notification, while preserving the existing rule that raw tool/lifecycle hooks do not appear as user-facing notifications.
- **Debug Surface Entry Points And Reporting**: The app menu, command palette, About diagnostics action, and Settings diagnostics actions now open the narrower Diagnostics, Usage Monitor, and Runtime Inspector surfaces directly. The Debug Console Report pane now launches the privacy-first Report Issue flow instead of generating the older broad report path from inside the console.
- **Debug Surface Routing Model Extraction**: Debug Console surface and tab routing now lives in a dedicated `DebugConsoleSurface.swift` model file instead of being embedded at the top of the main console view.
- **Debug Console Surface Split**: The Debug Console now has scoped surfaces for Diagnostics, Runtime Inspector, and Usage Monitor, with a left navigation rail grouping panes by Operate, Inspect, Observe, and Account. The full `Cmd+Option+L` console remains available, but Diagnostics/Usage/Runtime windows can now open independently instead of forcing every debugging task through one overloaded segmented tab strip.
- **Appearance Settings Reorganization**: The Appearance sidebar is now ordered around the surfaces users tune most often: Windows, Tabs, Hover Card, Font & Colors, Display, and Minimal Mode. App theme and window opacity moved out of Font & Colors into Windows, Display and Hover Card settings are grouped by task instead of one long toggle list, Minimal Mode shows its live status before hidden-element controls, and page summaries/search metadata now reflect the new locations.
- **Terminal Glyph Contrast Rescue**: Metal rendering now detects glyph-bearing cells whose resolved foreground and background colors are nearly indistinguishable (for example ANSI black text on Chau7's dark default background) and falls back to a readable foreground while preserving hidden text and wide-cell continuations. This fixes TUI content that was present and copyable but visually invisible in low-contrast color combinations.
- **Overlay Windows Close For Real**: Closing a secondary overlay window (red-X, `Cmd+Shift+W`, or closing its last tab) now tears the window down — gracefully closing its shells (the same path as closing a tab) and removing its host from `overlayHosts` — instead of only hiding it via `orderOut`. Previously a "closed" window lingered as a live, non-empty host in the append-only `overlayHosts`, so it was re-persisted on every autosave and on graceful quit and then recreated by restore on the next launch (the recurring stray single-shell window that "kept reopening after rebuild"); its shell process also leaked for the app's lifetime. There is no privileged "main" window: every overlay window is fully closeable, closing the last one clears persisted window state, and the status-bar summon (`showOverlay`) recreates a window when none remain.
- **Settings About Page Support Focus**: About now leads with app identity and support actions, adds a Copy Support Info button for version/build/system/log details, moves build/system/log fields under Diagnostics, removes unrelated active-profile summary context, and exposes Support, Diagnostics, and Acknowledgments as searchable anchors.
- **Sync & Backup Page Reorganization**: Sync & Backup now leads with settings export/import, follows with iCloud sync, puts reset under a Recovery section with its own search anchor, and moves profile automation into an Advanced disclosure while the page summary shows the live auto-switch state and rule count.
- **Profile Auto-Switch Settings Use The Live Switcher**: The Sync & Backup pane now edits `ProfileAutoSwitcher.shared` instead of a freshly-created switcher instance, so enabling/disabling auto-switching and editing rules affects the same runtime object terminal sessions evaluate.
- **Profile Auto-Switch Editor Completion**: The profile auto-switch rule editor now exposes every trigger supported by the underlying rule model: directory/glob, git repository name, SSH host, process name, and environment variable key/value. The editor trims values, disables saving incomplete rules, and warns when no settings profile exists to target.
- **Sync & Backup Destructive Action Safety**: Restoring from iCloud and importing a settings backup now ask for confirmation before replacing local settings, import previews show the selected filename plus available export timestamp/version, and the reset confirmation offers an "Export Settings..." action before resetting to defaults.
- **Sync & Backup Action Feedback**: The Sync & Backup pane now runs "Sync Now" as an immediate iCloud push instead of scheduling the debounced background sync path, and settings sync/restore/import/export actions report visible success, warning, or failure messages in the pane instead of only writing to logs.
- **Settings General Page Focus**: General now keeps only the app-basics controls users expect there: Launch at Login, Default Directory, Language, and an Advanced disclosure for config-file loading. Duplicate window actions stay in Appearance → Windows, Reset All Settings moved to General → Sync & Backup, and Debug Console moved to Safety & Privacy → Diagnostics with searchable metadata.
- **Settings Status Grid Alignment**: Shared settings status summaries now top-left align each grid cell inside its column, so Start Here, page summaries, General status, Graphics protocol information, and Minimal Mode status keep consistent icon gutters and text starts instead of centering short status blocks independently.
- **Settings Alignment Pass**: Shared settings action rows now carry small-control sizing, disabled state, accessibility labels, and destructive roles, and a reusable empty-state view keeps list surfaces aligned. Minimal Mode status, SSH Profiles, History, Config File, Remote pairing, API Tracking, Productivity permissions, LLM connection testing, Graphics feedback, and About links now use shared row/status/list rhythm instead of one-off horizontal layouts.
- **Settings Per-Page Summaries**: Every settings page now starts with a compact shared status strip showing enabled/disabled state, health, key active values, counts, paths, and warnings for that page. The summaries reuse `SettingsStatusGrid` for a consistent visual rhythm, and a surface test now requires every routed settings section to define summary coverage.
- **Settings Advanced Disclosure Pattern**: Settings now use a shared Advanced disclosure for non-daily controls and implementation detail. Context Optimization runtime/debug surfaces, Graphics protocol internals, Diagnostics raw paths and maintenance actions, Agent Control tab limits, and API Tracking proxy internals are collapsed by default while settings search can still expand Advanced sections when it targets a hidden row.
- **Settings Search Anchors**: Settings search results now jump to and highlight matching rows or section targets instead of only selecting the sidebar page. Searchable settings expose stable anchor IDs, shared settings rows render the highlight consistently, result hints are clickable, and nested settings surfaces such as Alerts tabs and Context Optimization Advanced open the required sub-surface before scrolling.
- **Settings Overloaded Page Split**: Remote Access and SSH Profiles are now separate Automation sidebar entries, Alerts replaces the Notifications sidebar title while keeping the tabbed alert-rule editor, History and Diagnostics split the former combined logs/history surface, and Context Optimization keeps mode/prefix up front with runtime/debug details collapsed under Advanced.
- **Settings Human-Facing Technical Titles**: Settings now presents technical panes with clearer human titles: Context Optimization, Agent Control, AI Context, API Tracking, Performance, and Command Safety. Internal config names and subsystem terms remain stable, while sidebar/search/localized copy uses the friendlier labels.
- **Settings Goal-Oriented Sidebar**: Settings groups now follow user goals instead of implementation buckets: General, Appearance, Terminal, AI Workflows, Automation, and Safety & Privacy. Existing panes keep their detail views and search metadata, while repositories/remote move under Automation and dangerous commands/notifications/logs move under Safety & Privacy.
- **Settings Start Here Dashboard**: Settings now open on a read-only "Start Here" page that summarizes Launch at Login, active profile, MCP status, remote status, notification status, Full Disk Access/protected-folder permission health, default directory, and event log path before users drill into editable panes.
- **Settings Entry Density Harmonized**: Shared settings rows now use a narrower label gutter, smaller control sizing, callout-scale labels, caption2 help text, denser vertical padding, smaller section headers, and named nested indentation tokens. One-off settings panels, popovers, previews, secondary lists, nested rows, and search/action lists now use the same settings spacing tokens instead of local 16-28pt padding, so individual entries across panes read as one compact system.
- **Settings Spacing And Status Density**: Settings content, cards, separators, section headers, and rows now use a tighter settings-specific rhythm. General Status is now a compact status summary that also surfaces Launch at Login, Menu Bar Only Mode, Agent Control, and Default Directory, and Graphics protocol information uses the same shared summary component to remove uneven gaps around the Sixel/Kitty protocol descriptions.
- **Settings Surface Coverage Review**: Settings search metadata now covers every routed sidebar section exactly once, with the Windows pane promoted into Appearance for app/window chrome controls and Display narrowed back to terminal output rendering. Menu bar only, floating-window mode, and font ligature visibility now round-trip through settings export/import, and the settings docs/tests were updated to keep pane routing and search metadata from drifting.
- **CTO Wrapper Surface Scoped To Read-Only Commands**: Command Token Optimization shadowed real binaries by prepending wrapper scripts to `PATH` — including *execution* commands (`python`, `python3`, `pip`, `pytest`, `go`, `swift`, `cargo`, `npm`, `git`, `docker`, `wget`, …). Wrapping a command you *run* means CTO owns its interpreter selection, environment, stdin, streaming, and exit codes, which produced the failures agents reported: a `python` wrapper on a machine with only `python3` failed with a branded `chau7: could not find real python binary` / exit 127 (the fast-path guard runs *before* the CTO-active check, so it fired even with CTO off). The wrapper surface is now scoped to read-only inspection commands only — `cat`, `ls`, `find`, `tree`, `grep`, `rg`, `diff`, `sed` (plus exec-only `head`, `tail`, `wc`) — where summarizing output is safe and idempotent. A wrapper is now installed only when the command's real binary resolves (no more shadowing a name with no target into exit 127), and `setup()` prunes wrappers no longer supported so an upgrade heals previously-poisoned names already on `PATH`. The `chau7_optim` binary retains its full parser set; only which commands are shadowed on `PATH` changed. Updated `TokenOptimizationCoreTests` rewrite-map coverage.
- **CTO Wrappers Resolve The Real Binary From The Shell's PATH, Not The App's**: The wrapper's hardcoded real-binary fast path was resolved from the GUI app's own `PATH` at generation time. A Finder/launchd-launched app inherits only the minimal `/usr/bin:/bin:…`, so the wrapper baked in the wrong binary — e.g. `python3` → `/usr/bin/python3` (Xcode 3.9) while the shell's `python3` is Homebrew's 3.14 with entirely different site-packages, so a command that worked in the user's terminal failed under an agent with `ModuleNotFoundError`. `resolveRealBinary` now resolves against `ShellLaunchEnvironment.preferredPATH()` — the exact PATH terminals launch with (Homebrew/volta/cargo/`~/bin` ahead of the system dirs) — so the hardcoded path matches what the command resolves to when actually run. This also lets Homebrew-only read commands like `tree`/`rg` resolve and install where they previously couldn't be seen.
- **CTO Optimizer Failures Fall Through Instead Of Suppressing The Command**: The wrapper's exit-code contract only treated codes 2 (clap parse) and 3 (intentional skip) as "fall through to the real binary"; every other code was taken as "optimized successfully", so an *internal* optimizer failure — an `anyhow` error (exit 1) or a panic (exit 101) — made the wrapper exit that code and never run the real command, with `2>/dev/null` hiding the reason. `chau7-optim` now maps both `Err` returns and panics to exit 3, so a broken optimizer falls through to the real binary (safe: the shadowed commands are read-only and idempotent) and prints the reason to stderr instead of swallowing it. Deliberate handler exit codes that follow real output — e.g. `grep`/`diff` no-match/differ semantics — are unaffected and still propagate as-is.
- **CTO Wrapper Install Diagnostics + Regression Tests**: `CTOManager.setup()` now logs an install summary (installed / skipped counts plus the skipped-command list) so "why isn't `<cmd>` optimized" is answerable from the logs — the skipped list surfaces the missing-real-binary condition that previously only manifested at runtime as a branded exit 127. Real-binary resolution is extracted into a pure `ctoResolveRealBinary` in `Chau7Core`, covered by unit tests for PATH-order preference (Homebrew ahead of `/usr/bin`, guarding the interpreter-mismatch regression), wrapper-directory skip (recursion guard), and nil-when-absent (the install-guard signal). A new `chau7-optim` integration test (`tests/exit_contract.rs`) locks the wrapper exit-code contract: internal error / panic → fall-through exit 3, clean optimization → 0, unhandled invocation → skip 3, and deliberate handler codes like `grep` no-match = 1 are preserved. `resolveRealBinary` takes an injectable PATH provider and exec probe (production defaults unchanged) so a test locks the resolution *junction* — that it scans the login-shell PATH, not the app's `ProcessInfo` PATH — without touching the real `~/.chau7`.
- **MAGI Council Configuration Split**: MAGI global `config.toml` now persists only runtime policy and the selected default council, while council-specific member bindings, persona-file mapping, weights, display name, and majority threshold live in `~/.chau7/magi/councils/<council-id>.toml` next to the editable council art file. Legacy `[members.*]` blocks in global config still load as a migration fallback, and future saves write member settings to the council TOML instead of the global config.
- **Chau7 Skills Managed Manifest Boundary**: Skills installs now only trust `.chau7-skill.json` files that are explicitly managed by Chau7 and whose `skill_id`, `provider`, and `scope` match the target being inspected. Foreign manifests are handled as unmanaged conflicts, while mismatched Chau7 manifests are treated as broken managed state and refuse mutation even with force.
- **Chau7 Skills `all` Source Discovery**: `chau7-cli skills ... all` now fails clearly when the source root is missing and enumerates every immediate source directory, including invalid folders without `SKILL.md`, so validation/install commands report invalid sources instead of silently skipping them and returning success.
- **Chau7CLI Provider Detection**: Default `chau7-cli skills` provider selection now respects conservative provider detection instead of marking Claude and Codex as explicitly requested. A provider is available by default only when its root exists or CLI is on `PATH`; `--provider claude|codex|all` remains the explicit override for fresh or custom setups.
- **Chau7 Skills Replacement Rollback**: Managed skill updates now move the existing target aside and restore it if the staged replacement move fails, avoiding the previous remove-then-move window where an install failure could leave the provider target missing despite a backup.
- **MAGI MCP Launch Contract**: MAGI launch verification now trusts the structured `agent_launch` contract (`prompt_input_visible`, `prompt_submitted`, `agent_running`) instead of re-polling tab buffers and duplicating provider readiness heuristics in the CLI. Incomplete launch verification fields fail clearly, while the MCP service remains the single owner of prompt-readiness probing.
- **MAGI MCP Boundary DTOs**: MAGI now talks to Chau7 MCP through typed request/response DTOs for launch, tab output/status, prompt submission, runtime/repo events, and collector tab lifecycle. Raw `[String: Any]` handling is confined to the JSON-RPC transport internals.
- **MAGI CLI Command Structure**: The `magi` executable entrypoint is now a small launcher, with command parsing/dispatch, the home TUI, config panel, first-run wizard, doctor checks, replay/share commands, and shared CLI support split into focused files for safer iteration.
- **MAGI Orchestrator Structure**: The MAGI MCP orchestration code is split into focused round running, output capture, evidence control, artifact checkpointing, and terminal rendering components so future protocol fixes can land in narrower files without changing runtime behavior.
- **MAGI Evidence And Veto Policy**: MAGI config now uses explicit `evidence_policy` values (`ask`, `auto_deny`, `preapproved`) instead of an ignored approval boolean, with legacy `evidence_requires_approval` values migrated on read. Veto behavior is now final-vote-only: position-round veto fields are retained as deliberation notes, but only vetoes emitted during a vote round can block final resolution.
- **MAGI Evidence State Handling**: Evidence requests now use the typed states `requested`, `approved`, `denied`, `skipped`, `failed`, and `fulfilled` with legacy status decoding for older artifacts. Disabled-web and unsupported collectors are skipped before approval prompts, collector tabs close through immediate cleanup defers, and nonzero collector exits now create failed evidence packets instead of fulfilled packets.
- **MAGI Lightweight Checkpoints**: Running MAGI stages now write lightweight `decision.json` plus `manifest.json` checkpoints instead of regenerating Markdown, transcript, graph, replay, and share render artifacts on every checkpoint. The manifest records run/bundle status and per-file byte counts plus SHA-256 hashes for rendered artifacts. Completed, failed, and interrupted runs still write the full artifact bundle, and terminal replay now includes verdict and vote rationales.
- **MAGI Verdict Resolution**: Engineering votes now resolve by canonical decision identity instead of grouping every matching verdict label together. Agent vote blocks include `decision_id`, `choice`, `conditions`, and `rationale`; `APPROVE` votes only form a majority when the actionable decision and material conditions match, while legacy outputs still parse through the older `vote` field.
- **MAGI Verdict Mode And Summary**: `magi` and `magi ask` now accept `--mode engineering|generic`; inferred mode output explains the matched rule. Completed runs print a final verdict summary with kind, decision, confidence, rationale, member votes, vetoes, and artifact path, while interactive home returns to `MAGI>` after each run instead of exiting.
- **MAGI Provider Configuration**: MAGI member `provider`, `class`, explicit `model`, and supported `reasoning` settings now resolve into the actual command launched through Chau7 MCP instead of only being displayed in config. Codex classes map to current local GPT model aliases with `model_reasoning_effort`, Claude classes map to its model aliases with `--effort`, Gemini classes map to `--model`, and the config panel now shows each member's resolved launch command plus whether the provider CLI exposes a reasoning flag.
- **MAGI Structured Output Collection**: `magi ask` now collects Melchior, Balthasar, and Casper outputs through a pending-member loop instead of fixed member-by-member waits, reads Chau7 runtime events before PTY output, uses small PTY tails during normal progress, escalates to full stable PTY output only for parse/repair/failure paths, waits past stale prior completion events before repairing a later round, and avoids repair on echoed prompt markers or partial blocks until output is idle/stable.
- **MAGI Deliberation Transcript**: Live `magi ask` output now renders the run as council phases — council online, private positions, cross-examination, fact gathering, facts in motion, final vote, and verdict — with compact member lines instead of raw internal request noise. Fact gathering is framed as approved deliberation material, vague evidence requests without runnable collectors are recorded as `skipped`, and the agent prompts now discourage evidence requests for subjective questions unless concrete external facts could change the vote.
- **MAGI Run Presentation**: `magi ask` now adds restrained ANSI color, clearer status labels, member-specific accents, collector state markers, and periodic progress pulses while it waits for agent output or structured repair. Live phases keep to compact member status lines and a single processing pulse; detailed vote/rationale content is reserved for the final verdict summary and artifacts. Styling automatically disables for non-interactive output, `NO_COLOR`, or `TERM=dumb`.
- **MAGI Council ASCII Art**: The MAGI ASCII logo is restored for interactive home and ask flows, and each council can now provide editable launch art in `~/.chau7/magi/councils/<council-id>.md` with a color hint and `## ASCII Art` block.
- **MAGI Council Tab Lifecycle**: Council agent tabs are renamed to `MAGI - Melchior`, `MAGI - Balthasar`, and `MAGI - Casper` as they launch, then auto-close after the run is checkpointed. A new `auto_close_agent_tabs` config setting, exposed in the MAGI config panel, keeps tabs open for debugging when disabled.
- **Completion tab highlight persists until you open the tab**: The green "finished" tab highlight no longer auto-clears after ~30s. When an agent finishes, its tab stays highlighted until you actually open that tab (opening a tab clears its non-persistent highlight), matching how permission highlights already stay until the prompt is resolved. The per-trigger default for the `finished` trigger now uses `autoClearSeconds: 0`, and a one-time migration (`notification.finished.persistUntilOpen.v1`) flips the old 30s default for existing users while leaving custom style configurations untouched.

### Added

- **Chau7CLI Repo Skills Support**: `chau7-cli skills` now supports `--scope repo` and optional `--repo PATH`. Repo-scope commands default sources to `<repo>/.chau7/skills/<skill-id>`, materialize Claude/Codex installs into `<repo>/.claude/skills/<skill-id>` and `<repo>/.codex/skills/<skill-id>`, keep temporary install state under the repo `.chau7` directory, and resolve relative validation paths like `.chau7/skills/repo-review` from the command working directory. This establishes the install/sync foundation for repo-specific MAGI councils.
- **Chau7CLI Local Installer**: Added `Scripts/install-chau7-cli.sh`, which builds the SwiftPM `chau7-cli` product and installs both `chau7-cli` and a `chau7` wrapper into `~/.local/bin` by default, so the documented `chau7 skills ...` command surface is available without adding a conflicting lowercase SwiftPM product.
- **Chau7CLI Skills Commands**: Added a testable `Chau7CLI` executable target and `chau7-cli` product with `skills list`, `skills doctor`, `skills install`, `skills update`, `skills uninstall`, `skills validate`, `skills diff`, and `skills sync`. The commands use the shared Skills validator, install inspector, planner, and installer to report bundled source validity, Claude/Codex user install state, managed diffs, safe installs/updates/syncs, and guarded uninstalls without touching real provider homes during tests.
- **Chau7 Built-In Agent Skills**: Added bundled `chau7-magi` and `chau7-mcp` Agent Skills under `Resources/Skills`. `chau7-magi` teaches when to run MAGI, how to invoke `magi`, how verdicts/artifacts/replay/share work, and why agents must not fake council output. `chau7-mcp` teaches safe Chau7 MCP tab/session orchestration, diagnostics, permission boundaries, and the rule to never kill Chau7 itself. The app bundler now copies raw built-in skills into `Contents/Resources/Skills`.
- **Chau7 Skills Installer**: Added the filesystem installer for managed Agent Skills. Installs now validate the source, build a pure install plan, refuse unmanaged conflicts unless forced, stage a copy before injecting `.chau7-skill.json`, validate the staged skill, back up replaced targets, atomically swap the install target, and return a structured final state without mutating the canonical source skill.
- **Chau7 Skills Install Planner**: Added a pure, heavily tested Agent Skills install planner that converts validated source facts, provider availability, managed manifests, installed file hashes, and target presence into deterministic install plans: missing targets install, same source hashes no-op, stale managed installs update, edited managed installs become modified, unmanaged target directories refuse as conflicts, invalid sources refuse, and unavailable providers report unsupported-provider plans.
- **Chau7 Skills Manifest Hashing**: Added deterministic SHA-256 hashing for managed Agent Skill files, excluding `.chau7-skill.json` and `.DS_Store`, plus manifest JSON creation/writing that records source/target metadata, aggregate source hashes, and per-file hashes for future install/update/drift detection.
- **Chau7 Skills Provider Targets**: Added Claude and Codex Agent Skills target resolvers in `Chau7Core/Skills` for user-scope (`~/.claude/skills/<skill-id>`, `~/.codex/skills/<skill-id>`) and repo-scope (`<repo>/.claude/skills/<skill-id>`, `<repo>/.codex/skills/<skill-id>`) materialization paths. Provider availability detection is conservative and reports explicit reasons when the provider root exists, the provider CLI is found on `PATH`, or the user explicitly requests that provider.
- **Chau7 Agent Skills Validator**: Added shared Agent Skills validation in `Chau7Core/Skills` for skill folders, required `SKILL.md` YAML frontmatter, required `name`/`description`, lowercase kebab-case skill names, folder/name matching, and standard optional `scripts`, `references`, and `assets` directories. Unknown and provider-specific frontmatter is intentionally allowed so Claude, Codex, and future provider extensions do not make an otherwise valid Agent Skill fail Chau7 validation.
- **Chau7 Skills Core Models**: Added the `Chau7Core/Skills` model layer for managing standard Agent Skills across provider and repository install targets. The new types define skill IDs/sources, providers, user/repo scopes, install targets, lifecycle states (`missing`, `installed`, `stale`, `modified`, `broken`, `unmanaged_conflict`, `unsupported_provider`, `invalid_source`), file hashes, Chau7 management manifests, install plans, and validation issues without introducing a competing skill package format.
- **MAGI Orchestration Regression Coverage**: Added fake-MCP and CLI-runtime tests for pending-member collection when one council member hangs, prompt-echo marker handling, engineering decision identity grouping, final-vote veto blocking, evidence-policy state mapping, collector nonzero-exit/timeout cleanup, stale replay/share artifact fallback, and provider command construction.
- **MCP tool documentation coverage gate**: Added `scripts/check-feature-coverage.mjs` and a `staged-feature-coverage` gate that hard-fails when an MCP tool is registered in `MCPSession.swift` without a canonical inventory row in `features.json` (it surfaced that `agent_launch` was undocumented — now added). Documented-but-removed tools warn rather than fail, and the narrow, false-positive-free check has a deliberate `CHAU7_SKIP_FEATURE_COVERAGE=1` bypass instead of a blanket `--no-verify`.
- **Generated feature inventory (single source of truth)**: `apps/chau7-macos/docs/features.json` is now the authoritative, human-editable feature manifest and `features.csv` is generated from it by `scripts/generate-features-csv.mjs` (`pnpm features:generate`). A `staged-features-csv-generated` gate runs `--check` and fails the commit when the committed CSV drifts from the manifest, so hand-editing the CSV or leaving it stale is caught deterministically. (The CSV was re-normalized to canonical minimal quoting; no feature values changed.)
- **features.csv structural gate**: Added `scripts/check-features-csv.mjs` and a `staged-features-csv` quality gate that deterministically rejects a malformed feature inventory (wrong column count, unquoted commas, invalid `Status`/`Differentiator`, blank rows) at commit time, closing the rot class that previously let dozens of malformed rows land unnoticed.
- **MAGI CLI Local Installer**: Added `Scripts/install-magi-cli.sh`, which builds the SwiftPM `magi` product and installs `magi` into `~/.local/bin` by default. It preserves uppercase `MAGI` invocation by relying on case-insensitive filesystems or by creating a separate alias when the install directory is case-sensitive.
- **MAGI: Multi-Agent Decision Protocol And CLI Foundation**: Added the core MAGI protocol models, first-run persona/config planning, structured council rounds, approved-evidence collection contracts, majority/veto verdict logic, and replay/share artifact rendering for a three-member decision council launched through Chau7 MCP. The new CLI surface is designed to run as `magi`/`MAGI`, ask questions, doctor/configure the setup, replay saved runs, and generate local share artifacts without hosted upload.
- **MAGI CLI Commands**: Packaged `magi` as a SwiftPM executable with `ask`, `doctor`, `config`, `replay`, and `share` flows. The CLI connects to Chau7 MCP for tab orchestration, writes repository-scoped run artifacts when launched inside a repo, falls back to the user's MAGI run store elsewhere, and keeps share output local in v1.
- **MAGI Production Run State And Artifacts**: Added a tested MAGI run state machine for checkpoints, failed/interrupted status, failure categories, denied-evidence counts, and deterministic run IDs. The artifact writer now lives in Chau7Core, writes the complete required bundle, and renders failure metadata into decision markdown, replay JSONL, graph JSON, terminal replay, and local share HTML so partial runs remain inspectable.
- **MAGI CLI Production Hardening**: `magi ask` now writes a failed preflight run artifact when Chau7 is not running or the MCP socket is missing, checkpoints orchestration after each durable stage, categorizes provider/tab/time-out/JSON/evidence/interruption failures, and handles partial artifacts by replaying from `replay.jsonl` or reusing an existing `share.html` when `decision.json` is unavailable.
- **MAGI Per-Run Technical Log**: Every MAGI run now writes an extra `technical.jsonl` alongside the required artifact bundle. It records correlated run/member/tab events for launch results, prompt visibility, prompt submission, agent-running checks, checkpoints, output polling, structured parse attempts, repairs, and failures without changing the v1 required artifact contract.
- **Remote (iOS): In-App Verbose Diagnostics Log With Export And Keystroke Capture**: There was no way for users to capture what the Remote app was doing when input "didn't send" or a tab failed to appear — only Console.app on a tethered Mac. A new on-device `DiagnosticsLog` records a bounded (8000-entry), disk-persisted ring of structured events across connection lifecycle, input/send attempts (with the block reason), tab-list updates, app lifecycle, and **performance samples** (resident memory via `task_vm_info`, thermal state, uptime, low-power). When enabled, it also records **every keystroke** typed in the app — text-field character deltas plus the control-key bar (esc/^C/arrows) — described human-readably (`<return>`, `<esc>`, `<delete N>`). Keystroke capture is privacy-gated: it ships **off** and is enabled only after an explicit **first-run consent prompt** (or by toggling it in Settings), so a fresh install never records typed secrets before the user has seen the disclosure. Settings → Diagnostics exposes a live, filterable viewer (by level/category/search) and a one-tap **Export** to a plain-text file via the share sheet. Everything stays on-device; nothing is uploaded until the user explicitly exports. New `DiagnosticsLog`/`DiagnosticsLogView` files registered in the iOS target.
- **Remote: Tab List Now Carries Repo, Branch, And AI Provider (`ai_provider`)**: The `TAB_LIST` descriptor gained an optional `ai_provider` field (sourced from each tab's detected AI tool / provider on macOS) alongside the existing project/branch names, so the iOS tab picker can present full context per tab rather than a bare title.
- **MCP: `agent_launch` — One-Call Multi-Agent Orchestration, Plus Discoverable Launch Tools**: The MCP server exposed only low-level tab primitives (`tab_create` / `tab_exec` / `tab_wait_ready` / `tab_submit_prompt`), so launching agents meant wiring them together by hand — and a tool search for "launch agent" surfaced *other* MCP servers because none of Chau7's tab tools mentioned agents (a real discoverability miss reported against PR-review workflows). Two fixes: (1) `tab_create` / `tab_exec` / `tab_submit_prompt` descriptions now name AI agents and the launch flow, so keyword search bridges intent ("launch agents") to mechanism. (2) A new `agent_launch` tool fans N agents (Claude Code, Codex, …) across fresh tabs in one call — composing `tab_create` → `tab_wait_ready` → `tab_exec` (+ prompt injection once the agent attaches). Params: `directory`, `agent_command` (default `claude`), `prompt`, `count`, `pr_number` (each tab runs `gh pr checkout <pr> && <agent>`), `window_id`, `ready_timeout_ms`; returns the created tab IDs (collect output via `tab_output(source='pty_log')`). The launch sequence now throttles between tab creation, readiness, exec, input, submit, and each next agent. Prompt delivery is reported per agent with `prompt_input_visible`, `prompt_submitted`, and `agent_running` fields; failures such as `input_not_visible` or `submitted_not_running` are not reported as launched. `count` is capped by the MCP tab limit. Excluded from `EVAL_MCP_CONTRACT.md` by design — it's a convenience layer with a non-deterministic attach step, not an eval-critical deterministic surface. New tests cover the PR-checkout command composition and prompt visibility needles; the MCP suites stay green.

### Security

- **Relay: Scoped, Single-Use, Fail-Closed Authentication Across The Worker, Go Agent, And iOS App**: An audit of the Cloudflare relay found auth that failed *open* by default (a forgotten/placeholder `RELAY_SECRET` ran the relay wide open), accepted the token in the URL query string (where it leaks into logs/proxies and could be replayed within a 5-minute window to take over a peer's WebSocket slot), and applied no rate limiting — while the iOS app sent no token at all. The token scheme is now **v2**: `v2.{ts}.{nonce}.{scope}.{sig}` signed over `v2:{deviceId}:{role}:{scope}:{ts}:{nonce}`, binding each token to one device, role (`mac`/`ios`), and endpoint scope (`connect`/`push`/`pending`), valid 120s, carried **only** in the `Authorization: Bearer` header. The relay verifies in constant time and the Durable Object enforces the `nonce` **single-use**, defeating capture-and-replay/connection-takeover. The Worker now **fails closed** — absent a configured secret it returns 503 unless `RELAY_ALLOW_UNAUTHENTICATED="true"` is explicitly set for rollout (logged). The shared secret is delivered to iOS through the existing pairing payload (`relay_secret`), so the iOS app (which previously did not authenticate) now mints tokens for its `connect` and `pending` calls; the Go agent moved its WebSocket token from the query string to the header. Relay token mint/verify, base64url, payload validation, APNs-removal, and rate-limit logic are covered by 43 new Node tests; the Go agent gains tests pinning the v2 wire format to the verifier.

### Changed

- **Events & Notifications Unification (Wave 1): One Timestamp Discipline, Event Spine Core, One Notification Identity/Text, One Wire Schema**: First wave of the events/notifications unification program. (1) *Timestamps*: ~45 ad-hoc `ISO8601DateFormatter()` sites now use the two shared `DateFormatters` instances, plus a tolerant `parseISO8601` accepting fractional and plain forms — output formats unchanged. (2) *Event spine core (unwired)*: new `EventEnvelope` (global monotonic seq, stable event ID, correlation ID, producer `occurredAt` vs `ingestedAt`), declarative `EventTopicCatalog` (parity-tested against the string-prefix heuristic it will replace), and `EventSpine` whose lock-serialized ingest guarantees stream order == seq order under concurrent producers; `EventJournal` now rides a generic `RingJournal` with its tests unchanged. (3) *Notification identity/timings*: one `NotificationIdentity` derivation now backs coalescing, rate-limit, authority, repeat-suppression, and post-close keys (golden byte-equality tests), and all six "don't repeat" windows are named in `NotificationTimings`. (4) *One text formatter*: `NotificationContentFormatter` replaces four divergent copies (AIEvent title/body switches, Live Activity headline, iOS scheduler strings, and — semantically — the Go push formatters), so the same event renders the same words on every surface. (5) *One wire schema*: the payloads triplicated across iOS/macOS/Go now live once in `Chau7Core/Remote/RemoteWirePayloads.swift`, with golden JSON fixtures round-trip-tested from both Swift and Go, and PROTOCOL.md updated with six previously undocumented frame types, the corrected `ACTIVITY_STATE` shape, and the REST `/pending`+push channel. (6) *First iOS unit coverage*: the pure remote-client units (backoff, frame rate limiter, telemetry buffer, deep-link parsing, ANSI stripping, relay-token minting) moved into Chau7Core with tests, including HMAC vectors pinning the relay-token contract shared with Go and the relay verifier.
- **MAGI Home TUI And Config Panel**: Running `magi`/`MAGI` without arguments now opens an interactive terminal home screen with progressive boot output, ASCII art, colored member panels after boot, boot-status lines ending on the selected council, an ask prompt, and inline help. Typing `--config` opens an editable configuration panel for member providers/classes and global switches instead of requiring users to remember separate commands.
- **MAGI Config Wizard: Shared Council Setup And TUI Styling**: `magi config` now starts with a shared setup option that applies one provider/class choice to Melchior, Balthasar, and Casper, while keeping the per-member path available. The wizard also uses clearer section headings and ANSI styling when the terminal supports it.
- **Relay: Reliability & Efficiency Hardening — Hibernatable WebSockets, Backpressure, Rate Limits, Input Caps, And Correct APNs Token Eviction**: Alongside the auth rework, the relay Durable Object was rebuilt on Cloudflare's **Hibernatable WebSockets API** so an idle mac↔iOS relay no longer pins the DO in memory or accrues duration billing and survives DO eviction. New protections: per-device, per-route **token-bucket rate limiting** (connect/push/pending); a 64 KB request-body cap with safe JSON parsing (malformed bodies now return 400, not 500); bounded, sanitized pending-state (capped array counts and per-field lengths) so a client can't grow relay storage without limit; a 1 MB relayed-frame cap with **backpressure** (slow receivers are shed instead of buffering unbounded); and a one-shot read-modify-write for dead-registration cleanup that removes a lost-update race. A real bug is fixed: a single oversized/malformed push made APNs return `400`, which the relay treated as "token invalid" and **deleted the victim's push registration** — a one-request denial of push. Removal is now keyed on the APNs `reason` (only `Unregistered`/`BadDeviceToken`/`DeviceTokenNotForTopic`/`TopicDisallowed`), and the alert payload drops the contradictory `content-available: 1` silent-push flag. The plaintext `RELAY_SECRET` was removed from `wrangler.toml` (it must be a Worker secret), the compatibility date was bumped, and Worker observability was enabled.

- **Rendering: Unfocused-But-Visible Tabs Throttle Their Redraw (new "Background View Refresh Cap"), And The Dead "Active Tab Refresh Cap" Now Actually Works**: A perf report flagged a visible-but-not-focused terminal view (e.g. the selected tab of a non-key window on a second screen) doing ~441 draws + ~287 MiB of grid-sync in a single 30 s window — the same up-to-120 fps cap as the focused view, for content the user isn't interacting with. Root cause: `minSyncInterval` was a global `1/120` constant that ignored interactivity, and the existing `activePollingRateCap` setting ("Active Tab Refresh Cap") had **zero runtime consumers** — a dead control whose help even claimed "idle tabs throttle automatically." Both are now wired through one interactivity-aware function: the focused view honors `activePollingRateCap` (`displayNative` → up to 120 fps, or 60/30), and a visible non-focused view throttles to the new **Background View Refresh Cap** (Settings → Terminal → Rendering, default **42 fps**, 1–120). Crucially the non-focused view stays **event-driven** (PTY-responsive, so switching to it is instant and the deliberate second-screen-streaming fix is preserved) — only its present/sync rate drops, cutting GPU + grid-sync cost for that view by ~3–8×. Focusing a throttled view forces one immediate sync so it's never stale. New `TerminalSyncRateTests` pin the rate function (active-cap passthrough, inactive throttle, clamp bounds).
- **Notifications: Defaults Now Fire Only For Agent Approval/Feedback And Completion — And Bounce The Dock**: Out of the box, notifications also fired for every shell command completion/failure, the AI "idle" heuristic, and mid-run tool failures — far more than wanted. The shipped default trigger set is now scoped to the two moments that matter: the agent is **waiting on you** (`permission` / `waiting_input` / `attention_required` / `elicitation`) and the agent has **finished working** (`finished` / `failed` / `response_failed`). Shell `command_finished`/`command_failed`, AI `idle`, and `tool_failed` are off by default (still toggleable in Settings → Notifications). All of those default notifications now **bounce the Dock icon** — informational (one bounce) for completion, critical (bounces until focused) for approval/feedback. Only the shipped defaults change; any customized trigger/action settings are preserved via the existing override layers. 3127 package tests (pre-existing `FileTailer`/output-queue timing tests flake under heavy parallel load).

### Fixed

- **Terminal Services Discovery Stalls**: Terminal views no longer advertise themselves as macOS Services pasteboard requestors, avoiding synchronous ShareKit and extension discovery on focus or menu validation. Explicit copy, paste, password AutoFill, text input, and the terminal context menu remain available.
- **Settings: Shared Golden-Ratio Layout Tokens**: Settings chrome, search, adaptive rows, cards, hints, badges, dividers, the titlebar profile selector, and individual settings panes now consume a shared SwiftUI style token scale instead of local padding/radius constants. The scale uses rounded golden-ratio steps so future settings views can stay visually consistent without ad hoc spacing.
- **Settings: Profile Selector Moved Into A Compact Native Titlebar**: The settings profile selector now lives in the macOS titlebar toolbar next to the native traffic-light chrome instead of taking a full content row. It displays "Default Settings" when no profile is active, and profile load/save actions live inside the selector menu.
- **Telemetry: Per-Repo `last_run_at` Never Parsed**: `TelemetryStore` writes run timestamps with fractional seconds but read `last_run_at` back with a no-fractional parser, so the per-repo "last run" date silently never resolved. The tolerant shared parser fixes it.
- **Remote: The REST `/pending` Recovery Channel Could Not Deliver Approvals Or Prompts**: Two cross-language schema drifts made the pending-state snapshot (used when the WebSocket is down or the app wakes from push) fail wholesale: the Go agent's re-encode dropped the approval `timestamp` that iOS required (any snapshot containing an approval failed to decode), and Go declared the prompt `detected_at` as a string while Swift sends a JSON number (the agent's prompt-list unmarshal always errored). The shared Swift payloads are now decode-tolerant, the Go structs mirror the full schema losslessly, and new golden fixtures round-trip-tested from both Swift and Go prevent this class of drift from returning.
- **MAGI Evidence Collector Cleanup**: Approved evidence collectors now close their temporary Chau7 tabs after MAGI captures the output, recording the close attempt in `technical.jsonl`, so successful collection no longer leaves a trail of almost-empty shell tabs. Evidence requests with no explicit proposed collector no longer silently default to `local.git_status`, which kept turning generic questions into odd repo-status collection rounds.
- **MAGI Run Presentation**: Long agent waits now render as one in-place processing stream instead of accumulating wall-of-text progress lines. The default stream uses lightly theatrical MAGI diagnostics, and councils can replace the phrase deck through the editable `## Processing Lines` section in `~/.chau7/magi/councils/<council-id>.md`; detailed polling and repair data remain in `technical.jsonl`.
- **MAGI Public Rationale Display**: Phase results shown in the live terminal no longer clip the parsed public agent output with ellipses. Private positions and final votes wrap across aligned continuation lines, so the visible rationale is readable without falling back to the raw transcript.
- **MAGI Prompt Injection Readiness**: `agent_launch` now waits for a recognizable provider input surface in the live tab buffer before typing the MAGI prompt, so command detection alone cannot race ahead of a still-booting Codex/Claude/Gemini TUI. `tab_output(source: "pty_log")` now prefers the tab-local transcript before any configured provider log path.
- **MAGI Agent Launch Verification**: MAGI launch checks now rely on `agent_launch`'s structured prompt verification fields and propagate MCP prompt failures directly, avoiding a second CLI-side copy of provider readiness and responsive-output heuristics.
- **MAGI Agent Launch Exit Detection**: `agent_launch` now caps prompt-injection waits and fails fast with `agent_exited_before_prompt` when a launched provider exits or returns to the shell before receiving the prompt, so MAGI reports a concrete launch failure instead of timing out on the MCP socket.
- **MAGI Event-Backed Result Capture**: MAGI now polls Chau7's per-tab AI event stream alongside `tab_output(source: "pty_log")` when waiting for structured council blocks. This lets the orchestrator parse completed Codex/Claude/Gemini turn results that arrive through agent completion notifications even when the terminal transcript tail does not contain the final marked JSON block.
- **MAGI MCP Contract Preflight**: `magi ask` now probes the running Chau7 MCP socket for filtered, full-message `repo_get_events` support before launching any agents. If the app process is still an older build, MAGI fails immediately with a restart instruction instead of waiting through a round that cannot read event-backed outputs.
- **MAGI Config Wizard Visibility**: The first-run wizard now renders provider and class choices as explicit numbered lists before each prompt, and non-interactive launches explain the detected stdin/stdout TTY state instead of looking like a silent or blank config flow.
- **FileTailer: A Line Written Immediately After `start()` Is No Longer Dropped**: `FileTailer.start()` captured its baseline byte offset *asynchronously* on its private queue, so a write that landed between `start()` returning and the queue running (a monitor that starts then a history/event line lands, or a test that appends right after) could race the offset capture — `startOnQueue` would read `currentFileSize()` *after* the append, set the offset past the new line, and skip it permanently (kqueue had already fired; the safety poll sees no growth). `start()` now captures the offset and arms the watch synchronously before returning, closing the window. This is what made the `MonitorLifecycleIntegrationTests` (HistoryIdleMonitor) flake under full-suite load and, via the leaked-timer churn it caused, the intermittent `MarkdownRunbookInlineRenderingTests` abort; the full suite is now green across repeated runs.
- **Remote: Multi-Window Macs Now Expose Every Tab To iOS (Not Just The Primary Window's)**: `RemoteControlManager` was wired to a single `overlayModel` (the primary window), so when more than one Chau7 window was open, the iOS tab list, activity feed, interactive prompts, input routing, and snapshots all silently ignored the other windows' tabs. All of these now resolve across **every** registered overlay window via `TerminalControlService.allModels`: the tab list aggregates (de-duplicated by id), input/snapshot/tab-switch look the target up in whichever window owns it, AI-state subscriptions cover all windows, and a new `overlayTabsDidChange` broadcast refreshes the remote list when a non-primary window's tabs or selection change. The remote viewer's selected tab is now tracked independently (`remoteSelectedTabUUID`) of any window's own focus, so iOS can drive a tab living in a background window.
- **Remote (iOS): Terminal Input Now Actually Sends, And Failures Are Visible**: In the multiline (`axis: .vertical`) input field the Return key inserted a newline instead of firing `onSubmit`, so pressing return appeared to do nothing — the core "input text isn't sent" report. A trailing newline is now treated as a send (when hold-to-send is off), the send button uses an explicit action, every send attempt is logged with its outcome, and a successful send clears any stale "blocked" banner. Blocked sends now report a specific reason (session-not-ready / tab-unavailable / encrypt-failed) to both the error banner and the diagnostics log.
- **Remote (iOS): Header Shows Connection Status Instead Of A Static Title**: The terminal tab's navigation bar showed a fixed "Chau7 Remote" title; it now shows the live connection status (status dot + text) in the title position, with **Pair** (leading) and **Connect/Disconnect** (trailing) actions, and a slim error banner that only appears when there is an error to report.
- **Remote (iOS): Full-Width Tab Picker With Repo And AI Provider**: The tab selector was a narrow capsule menu showing only the tab title. It's now a full-width control that opens a picker sheet listing every remote tab as a rich, full-width row — tab name, repo name, branch, and AI provider — with the active tab checked.
- **Rendering: ASCII Glyph Fast Path Removes Per-Cell Allocation From The Metal Render Hot Path**: `updateInstanceBuffer` resolved every cell's glyph through a `Data`-keyed dictionary, allocating a fresh `Data` (and hashing it) per cell per frame — ~21k heap allocations *per frame* for a full 273×79 grid of ordinary text, the per-frame churn a render sample flagged (alongside 3.1M glyph lookups). Single-byte printable ASCII (the vast majority of cells) now resolves through a flat 512-entry array keyed by `byte<<2|style` with no `Data` and no dictionary hash; multi-byte clusters (emoji, box-drawing, wide CJK, ligatures) keep the existing cache path unchanged. The flat cache resolves lazily via the slow path and clears on atlas reset. 14 renderer tests green.
- **Rendering: Ligature Cache No Longer Thrashes (Real Ligatures Protected From Miss Churn) + Display-Reconfig Re-Clamp Is Debounced**: Two perf-report follow-ups. (1) The Metal ligature cache stored *misses* (every 2–3 char run that isn't a ligature — an effectively unbounded keyspace of ordinary text) in the same 4096-entry map as real ligature *hits*, so transient miss churn constantly hit the cap and evicted the small, stable set of genuine ligatures — re-rasterizing them into new atlas slots (the ~24 cache trims/6 min the report observed). Hits and misses now live in separate caches: real ligatures are kept in their own map (font GSUB × 4 styles — small, self-bounding) and can never be evicted by miss churn, while misses are FIFO-bounded on their own. (2) `didChangeScreenParametersNotification` fires in bursts during a display reconfiguration (resolution change, monitor plug/unplug, ProMotion switch); re-clamping every overlay window per event is wasteful, so the re-clamp is now coalesced behind a 250 ms debounce. Renderer + memory-policy suites green (16 tests).
- **Detection: A Plain Shell Can No Longer Be Misdetected As An AI Tool From Incidental Output**: A shell tab whose last command was `git push` showed up as "ChatGPT". Root cause: the live output-pattern detector scans the last ~2 KB of terminal output against per-tool fingerprints, ChatGPT's fingerprints included the bare substring `openai.com/v1` (the OpenAI REST endpoint that appears in any project's code/logs/diffs — the Mockup repo literally contains it), and `AIDetectionState` accepted an output match as *originating* a brand-new identity on a tab with no established AI context. Two fixes: (1) output matching now only **originates** a new identity when a live signal corroborates it — a child process in the tab's process tree matching the tool — so incidental text can't flip a plain shell; recognized launches still originate through the high-confidence command path, and output still freely *confirms* an existing identity. (2) Purged the incidental-text fingerprints: the `openai.com/v1` / `openai.com/v1/chat` API-endpoint patterns and the bare `claude.ai` website mention, which were detection liabilities rather than CLI banners. New tests cover the corroboration gate and assert the OpenAI endpoint no longer detects ChatGPT. 3127 package tests.
- **Editor: No Spurious Horizontal Scroll Bar In The Side-Panel Text Editor**: With word wrap on (the default), the editor still showed a horizontal scroll bar — the scroller was hardcoded on regardless of wrap state, and the line-number gutter never re-tiled the scroll view when its `ruleThickness` changed, letting the document view keep its old width and spill under the wider gutter. The horizontal scroller is now tied to word-wrap state (off while wrapping, on only for no-wrap long-line editing), and the gutter calls `tile()` whenever its width changes. 3127 package tests.
- **Logs: Append-Only AI Event Queues Are Bounded At Launch**: The hook-written event queues (`~/.chau7/claude-events.jsonl`, observed at ~159 MB / 400k lines, and `~/.ai-events.log`) are tailed by live monitors but nothing rotated them, so they grew without bound. These are transient signal queues — the durable record is `runs.db` — so at monitor start, before the `FileTailer` attaches and while the writer is quiescent, Chau7 now compacts an oversized file to its most recent ~8 MB (trimmed forward to a line boundary so no partial line survives) via a new `LogFileCompactor`. Safe by construction: the tailer seeks to EOF on start so it never re-reads the file, and compaction runs only at launch when no Chau7-spawned AI session is producing events. New `LogFileCompactorTests` cover the compaction, line-boundary trim, under-threshold no-op, and missing-file cases. 3127 package tests.
- **Telemetry: 30-Day Retention For The Run Database (Configurable) Stops Its Unbounded Growth**: `runs.db` stores full turn content and tool-call I/O for every AI run with no retention — and the 7-day `PRAGMA incremental_vacuum` was a silent no-op because the database was never created with `auto_vacuum`, so it grew without bound (observed at ~973 MB). At launch (deferred, post-first-paint, off the main thread) Chau7 now deletes runs older than a configurable window — default **30 days**, set in Settings → Logs & History (`0` = keep forever) — cascading to their turns / tool_calls / latency samples via `ON DELETE CASCADE`, then runs a full `VACUUM` to reclaim the freed disk (only when rows were actually removed, so the rewrite is never paid for a no-op pass). New tests exercise the prune (cutoff, cascade, disabled, clamp) against a throwaway database — never the shared store, since `swift test` does not isolate the home. 3127 package tests (one pre-existing `FileTailer` poll-timeout test flakes under heavy parallel load).
- **Telemetry: "Input Latency" No Longer Counts Shell Command Runtime**: The per-session input-latency metric is meant to measure keystroke→echo (local PTY/UI responsiveness), but it started its timer on *any* non-empty input — including the Enter that submits a command — and stopped at the next PTY output. AI sessions cleared the timer on submission; plain shell tabs did not, so submitting `make` / `git` / a build recorded the command's entire runtime as "input latency", producing misleading multi-second p50/p95 spikes (12 of 14 observed spikes were `app=shell`, some near the 10s cap). The timer now starts only for character/edit input and is dropped on submission for all sessions, so the metric reflects actual echo latency. No behavior change to the terminal itself; submission still processes identically. 3127 package tests (one pre-existing `FileTailer` poll-timeout test flakes under heavy parallel load).
- **Rendering: Full-Screen TUIs No Longer Latch A Stale Width When A Resize Lands During Their Boot**: A relative-cursor TUI renderer (Claude Code's Ink, and the same class of bug for any full-screen TUI) reads the terminal width once at boot and only re-reads it on a `SIGWINCH` `resize` event. Chau7 spawns the child at the size available when the tab starts, but a `layout()` pass routinely resizes the view during the child's ~1–2s boot (toolbar/tab-bar/window-open animation settling). The kernel's `SIGWINCH` for that resize fires *before* the child installs its handler, so the child misses it, keeps the stale width, and — because Ink only diff-repaints (no full clear) — its relative `CSI A`/`CSI G`/`EL` cursor math drifts off-by-N for the rest of the session: assistant output draws over the input line, the `❯` prompt duplicates onto two rows, and a finished "computing" spinner never clears. Diagnosed by replaying a real Claude PTY capture through the headless emulator — clean at the native 135 columns, corrupt at 134 — proving the emulator and Metal renderer are faithful and the fault is purely a width-model desync. Fixed by re-delivering `SIGWINCH` to the PTY foreground process group a short, coalesced moment after each resize (`chau7_terminal_nudge_winsize` → `tcgetpgrp` + `killpg`; a plain same-size `TIOCSWINSZ` is silent on Darwin, which only signals on a dimension *change*), so a late-attached handler still re-reads the authoritative size. New emulator regression tests pin full-width-line wrap (`+1` row, not `+2`), `CR CR LF` separator stacking, ambiguous/spinner glyph width 1, the clean native-width replay, and width-mismatch layout drift. 84 chau7_terminal tests (incl. one pre-existing HUP-drain timing test that flakes under heavy local load), warnings-as-errors build clean.
- **Tests: Ungated The Remaining 46 Dead Test Files (+911 Tests), Fixing The Production Bugs They Surfaced**: 46 test files (~1,000 `func test`s) sat behind `#if !SWIFT_PACKAGE`, so SwiftPM never compiled them — exactly the stability-critical subsystems (Overlay tab lifecycle, Terminal session, SplitPanes, Migration, History, Runtime, MCP, Scripting, Settings) the audit flagged as under-covered. All are now ungated, repaired against the current Sources API, and made hermetic (cross-suite state isolated in setUp/tearDown: UserDefaults, `FeatureSettings.shared`, `KnownRepoIdentityStore`, the on-disk `TabRestoreBundleStore`, the system pasteboard, `MemoryPressureResponder`/`CTOStateFile` overrides). The package suite goes from 2209 → **3120 tests, all green**. As the notification-test precedent predicted, the ungated tests caught real latent production bugs — all fixed: `GitDiffTracker.currentFileModDates` mangled relative paths when the repo root was a symlink (`/var` vs `/private/var`), producing entries like `/privateexample.txt`; `TelemetryStore.finalizeRun`'s UPDATE never wrote the `metadata` column, dropping deferred content-extraction markers; `RemoteViewerMode.handleViewerConnection` created duplicate pending entries (and duplicate approval prompts) for a reconnecting viewer; `ScriptingAPI.handleListTabs` was permanently broken (the `tab_list` array response never decoded, always returning empty); `RuntimeIsolation.expandTilde` mishandled a bare `~`; `OverlayTabsModel.reopenClosedTab` silently dropped the tab's repo group; `TerminalSessionModel.restoreAIMetadata` clobbered freshly-restored lifecycle fields to nil on secondary calls; and `handleShellRepoRootReport` marked a session as a git repo at a bogus path for empty/relative reports. A pre-commit guard now rejects any new `#if !SWIFT_PACKAGE` in `Tests/` so dead gates can't return.
- **Memory/Cleanup: Cache Caps, Clipboard Discipline, And Dead Render API Removed**: (1) Clipboard history persisted unbounded payloads into the UserDefaults plist — a copied multi-MB log went straight into prefs (the exact bloat class the restore-index work evicted); stored items now truncate at 100KB (the live pasteboard keeps the full text), and `paste()` persists its reorder so history order survives relaunch (it silently reverted before). (2) The Claude/Codex session-resolver metadata caches and `ClaudeCodeMonitor.activeSessions` were unbounded for the process lifetime; the resolvers cap at 256 entries and closed monitor sessions evict after a 5-minute grace period (skipped if the session re-opens). (3) Rust: aborted near-max graphics sequences (Sixel/Kitty/iTerm2) kept up to 64MB of `Vec` capacity per buffer — abort paths now `shrink_to(4096)`; the decoded-image pending store gains a defensive 16-image cap (oldest dropped, logged) in case a consumer stalls. (4) Dead code removed: `OverlayTabsModel.saveTabState` + the instance backup path (zero callers, with instance-level archive fingerprints duplicating the static multi-window accounting for the same directory), and `OptimalMetalView`'s unused frame-pacing API (a CVDisplayLink callback whose `Unmanaged` self could race deinit, a `renderImmediately()` toggling display sync around a draw, a `nextDrawable(timeout:)` ignoring its timeout — hazards waiting for a first caller). 2209 package tests, 77 chau7_terminal tests green.
- **Concurrency: Small-Race Tail — Log Sink, Event-Drain Generations, Deallocation Flag, Poll Diagnostics, Usage Snapshot, Reset/Persist Race**: Six formally-racy stragglers: `Log.sink` (a closure reference read on every log call from every thread, assignable at runtime by the debug console) is now lock-guarded; `TerminalEventDrain` replaces its plain `cancelled` Bool (written on main, read on the drain thread — UB) with a lock-guarded generation counter, so each run captures its generation and any start/stop invalidates older loops without the fragile `stop(); cancelled = false` reset; `RustTerminalView.isBeingDeallocated` (written in deinit, read by drain threads) is lock-guarded; the trace-only poll counters mutated from both drain paths take a diagnostics lock (only when trace is enabled); `UsageMonitor.refreshNow` snapshots `selectedLatencyTimeRange`/`selectedLatencyProvider` before hopping off-main (the same pattern `refreshLatencySection` already used); and `KnownRepoIdentityStore.reset()` cancels the pending debounced persist — a `record()` just before reset used to fire ≤500ms later and re-create the key the user explicitly cleared. 2209 package tests green.
- **Reliability: Persist-Convention Sweep — A Dozen Silent Failures Now Speak**: The remaining `try?`-swallows-everything stragglers across second-tier persistence and IPC: `ConfigFileWatcher` logged "created config" even when the write failed (read-only repo/sandbox) — success logs now gate on the write; `FeatureSettings.mcpProfiles`, `EditorConfig.save`, `DangerousCommandGuard` allowlists (save *and* load), and `ProfileAutoSwitcher` rules all route through `Persist.encodeLogged`/`decodeLogged`; SSH import now returns nil for a corrupt file (previously `0`, indistinguishable from "all duplicates") and export logs encode failures; remote approval-request frames and approval-context decodes log instead of vanishing (a security-adjacent flow must never fail silently); MCP telemetry encode failures still degrade to valid empty JSON but are logged (an empty response that's actually an encode bug was invisible); the Claude statusLine *uninstall* sets `lastErrorMessage` when the hook may still be installed; per-repo `injection.json` corruption is logged like the global rules (a typo'd hand-written rule was silently ignored); scrollback reload distinguishes "no cache" from a failed read; the dashboard's companion-plan skeleton write is logged on failure. Also: `clusterString` now bounds-checks against the cluster buffer length (the one of three consumers that didn't), and three `overlayHosts.last!` force-unwraps after `.append` use the appended local instead. 2209 package tests green.
- **Build: Local Release Hygiene — Real Versions, Pinned Toolchain, Correct Signing Order, No New Dead Test Gates**: Four local-pipeline fixes (per project policy, all CI remains local pre-commit/pre-push/build — no hosted CI added). (1) `build-app.sh`/`build-dist.sh` derived nothing: a local `build-dist.sh --pkg` release shipped `CFBundleShortVersionString=1.0` unless the operator remembered `CHAU7_VERSION` — breaking update checks and crash-report triage. The version now derives from the latest `v*` tag (`-dev` suffix for dev builds), and distribution builds *fail loudly* when neither a tag nor `CHAU7_VERSION` is available. (2) A `rust-toolchain.toml` pins rustc 1.96.0 (+rustfmt/clippy) so the dylibs come from the same compiler on every machine instead of floating per install. (3) `chau7_codesign_with_identity` added `--deep` for bundles — re-signing all the nested Mach-Os that `chau7_codesign_nested_code` had just carefully signed inside-out, overwriting their per-binary identifiers (and Apple deprecates `--deep`); the inside-out flow now stands alone. (4) The pre-commit anti-slop guard rejects new `#if !SWIFT_PACKAGE` gates in `Tests/` — the pattern that silently killed ~990 test functions can no longer be reintroduced. 2209 package tests green.
- **FFI: ABI Version Handshake + Struct Layout Probes Pin The Swift/Rust Contract**: The `#[repr(C)]` structs crossing the FFI boundary (GridSnapshot read 60×/s, CellData, DebugState, FFIImageData, FFIShellEvent) are hand-mirrored in Swift with — until now — no compile- or run-time verification: one field added on the Rust side without updating the scattered Swift mirrors meant silent memory corruption on every frame. The dylib now exports `chau7_terminal_abi_version()` plus `sizeof` probes for all five shared structs, and the Swift loader verifies them right after `dlopen`, *before* binding any symbols — a mismatched dylib (easy to load via `CHAU7_RUST_LIB_PATH` or the DEBUG dev paths) refuses to bind and surfaces the terminal-creation error card instead of corrupting memory. Pre-probe dylibs load as before. A new `RustDylibIntegrationTests` exercises the real built dylib end-to-end (dlopen → handshake → layout probes → PTY spawn with argv/cwd → output round-trip → grid snapshot field access), closing the "FFI boundary effectively untested on the Swift side" gap; the probe immediately proved its worth in development by flagging a size-vs-stride comparison bug. 2209 package tests green.
- **Rust: The Entire `chau7_parse` Acceleration Layer Is Restored (It Had Been Accidentally Deleted)**: Commit `4c95551c` ("Add local CI…", March 7) accidentally replaced the 932-line `chau7_parse/src/lib.rs` with a blank line during the mass lint sweep — the very commit whose message says "Add unsafe to 17 FFI functions in chau7_parse". Since then every build shipped a 16KB dylib exporting *zero symbols*, and all four Swift accelerators (`RustAnsiParser`, `RustPatternMatcher`, `RustEscapeSanitizer`, `RustCommandRisk`) plus the dim patcher silently fell back to their Swift paths forever — detectable only via a one-time stderr line. The source is restored from the pre-deletion commit, the originally-intended Rust 2024 fixes are applied for real this time (`unsafe extern "C"` + safety docs on all 14 pointer-taking FFI functions), and clippy is clean workspace-wide. All 16 original tests pass; `nm` confirms every Swift-expected symbol exports. Bonus: `build-rust.sh` now normalizes both dylibs' install names to `@rpath/` — cargo's default embedded the absolute build path, leaking the build machine layout into signed artifacts. 363+16+77 Rust tests, 2208 package tests green.
- **Helpers: Orphaned chau7-proxy/chau7-remote Exit When The App Dies, And Proxy Restarts Back Off**: Neither Go helper had parent-death detection. If Chau7 crashed (the OOM-jetsam scenario is real), the orphaned proxy kept holding its port — and the relaunched app's new proxy then crash-looped on bind *every 2 seconds forever* (no backoff, no cap); an orphaned remote agent reconnected to the relaunched app's single-client IPC socket, ping-ponging with the fresh agent over the one client slot while presenting a duplicate identity to the relay. Both helpers now run a `watchParentProcess` goroutine (exit when reparented to PID 1 or away from `CHAU7_PARENT_PID`, which both spawn paths now pass), and the proxy's auto-restart uses exponential backoff (2s→60s cap, never gives up, attempt counter resets after a healthy >60s run). 2208 package tests + both Go suites green.
- **Memory: A Self-Imposed Footprint Ceiling Triggers Reclamation Before The OS Does**: Non-selected tabs only demoted to `.hidden` (flushing their scrollback rings to disk) when an *OS* pressure signal arrived — and on big-RAM Macs that signal fires very late: the 31GB incident hit the jetsam/WindowServer cascade before any signal shrank a cache. `MemoryPressureResponder` now polls its own `phys_footprint` every 30s against a self-imposed ceiling (a quarter of physical memory, clamped to 4–12GB; a terminal past that has runaway accumulation regardless of machine size) and synthesizes pressure when crossed — driving the exact same demote-to-`.hidden` + coordinator-reclaim machinery as the OS signal, with a 60s re-trigger cooldown and escalation to the aggressive tier at 1.5× the ceiling. 3 ceiling-policy tests; 2208 package tests green.
- **Metal: GPU Purgeable-State Volatility Actually Runs — At Window Granularity**: The documented "`.hidden`: mark Metal volatile" tier was dead code (`register(metalVolatility:)` had zero production callers) and *latently wrong*: the Metal coordinator is shared per window, so per-tab registration would have marked the active tab's glyph atlas volatile when any background tab demoted. The per-tab volatility plumbing is removed; instead, `TerminalMemoryReclaimer` now marks a window's GPU resources (16MB glyph atlas + instance/uniform/vertex buffers) volatile under *critical* pressure when that window is fully invisible (hidden, miniaturized, or occluded), and promotion runs at the top of the window's next draw. Two latent rebuild bugs fixed on the way: `setAtlasPurgeableState` only checked the atlas's prior state (a reclaimed instance/uniform buffer rendered stale rows undetected — it now reports reclamation if *any* resource was emptied), and the static vertex quad — written once at init and never rebuilt — is rewritten in place when reclaimed (previously every glyph would have rendered garbage forever). The gated `TabGraphicsMemoryManagerTests` file was ungated and rewritten for the new surface (3 tests now run under SwiftPM). 2205 package tests green.
- **Memory: The Dead Reclamation Wiring Behind The 31GB OOM Incident Is Connected**: The June 2026 OOM came from accumulation paths that were *designed* to be reclaimable but never wired. Now wired: (1) `lastRenderedSnapshot` — one full Retina window bitmap per ever-selected tab with literally zero clearing sites (~20–56MB each; 27 tabs ≈ 0.5–1.5GB invisible) — is cleared by distance pruning on tab switch, by `.releaseAll` snapshot release, and under memory pressure. (2) `cachedBufferLines` — a full Swift `[String]` duplicate of the Rust scrollback ring — is nilled on `.hidden` demotion (keeping it resident defeated the entire disk-flush reclamation) and under pressure. (3) A new `TerminalMemoryReclaimer` registers with `MemoryPressureCoordinator` — whose only registrant until now was the 10MB/tab transcript ring — and on warning clears non-selected tabs' snapshot/buffer/search caches, on critical clears everything (all regenerable from Rust state). (4) `ScrollbackMemoryManager.purgeCache` — documented as "called when the tab is closed" with zero callers — now actually runs on tab close (with `CommandBlockManager.clearBlocks` and the pinned restore-fallback state), and a startup sweep deletes orphaned `.gz` cache files for tabs that no longer exist. 2202 package tests green.
- **Watchdogs: File Monitors And The Dylib Loader Retry Instead Of Permanently Giving Up**: Three "one strike and you're out" failure modes, all violating the project's watchdogs-should-reset principle. (1) `FileMonitor` (snippet dirs, split-pane config) retried a delete/rename re-open exactly once after 200ms — if the path was momentarily gone (typical mid-atomic-replace), monitoring stopped forever; it now retries with exponential backoff (0.2s→5s cap) until stopped, with all state queue-confined. (2) `FileTailer`'s kqueue source watched the original inode — after the tailed file was atomically replaced, it never fired again and silently degraded to the 5x-slower safety poll; rename events now re-arm the source against the new inode (with retry while the path is mid-replace). Its `readToEnd()` whole-region gulp is also bounded now (chunked reads, per-tick budget with rescheduled continuation), so a runaway multi-GB JSONL can't be read into memory at once. (3) `RustTerminalFFI`'s `loadAttempted` flag made a single failed `dlopen` — e.g. during a hot-swap binary copy — permanently disable terminal creation until relaunch; failed loads now retry after a 5s cooldown, and `isAvailable` reads the function table under the lock. 2202 package tests green.
- **Monitoring: Five Cross-Thread Races In The Monitor Subsystems Closed**: (1) `DevServerMonitor`'s public API (start/stop/setCommandHint/checkOutput) ran on main while its burst/liveness/one-shot timers mutated the same unsynchronized state (`currentServer`, `lastCommandHint`, timers, PID caches) on a private queue — torn `DevServerInfo` reads and racy timer teardown; every entry point now hops onto the private serial queue (output sanitization moves off main as a bonus). (2) `FileTailer.start()/stop()` mutated `buffer`/`offset`/`readHandle` from the caller's thread while a tick ran on the tailer queue — `DispatchSource.cancel()` doesn't wait for in-flight handlers, so `stop()` could close the handle under an active read (fd-recycling hazard); both now run on the tailer queue, with `stop` capturing self strongly so teardown survives owner release. (3) `ShellEventDetector.processOutput` (session output queue) read `lastDirectory`/`ownerTabID` while main mutated them; both are now synchronized via the existing pattern queue. (4) `ProcessTreeSnapshotService` decided timer start/stop under its lock but acted after releasing it — a last-unsubscribe racing a first-subscribe could cancel the new subscriber's timer, silently killing live tab-name detection (the exact watchdog failure mode from project history); timer assignment/cancel now happens atomically under the lock. (5) `RemoteIPCServer.disconnectClient` hopped to MainActor to mutate queue-owned `clientFD`/`clientSource`/`buffer` — both call sites are already on the IPC queue and now disconnect inline; the self-comparing dead fd guard in `send()` is gone. 2202 package tests green.
- **MCP: The `AcrossWindows` Method Family Honors The Any-Thread Contract**: `TerminalControlService`'s class doc promises "all methods are safe to call from any thread — dispatches to main as needed", and most methods use `onMain` — but seven didn't: `applyNotificationStyleAcrossWindows`, `tabExistsAcrossWindows`, `focusTabAcrossWindows`, `badgeTabAcrossWindows`, `insertSnippetAcrossWindows`, `clearPersistentNotificationStyleAcrossWindows`, and `findSession` read `allModels`/`model.tabs` and called `OverlayTabsModel` mutators directly on the caller's thread. Today's callers happen to be main-ish so this was latent — but the first background MCP `runtime_*` wiring would have mutated main-thread-owned tab state off-main. All seven now wrap in `onMain` like their siblings. 2202 package tests green.
- **PTY: Resize Can No Longer Block The Main Thread Behind A Backpressured Write**: `Chau7Terminal::resize` took the `pty_handle` mutex — the same mutex `send_bytes`/`PtyWrite` hold during a *blocking* `write_all` when the child stops reading stdin. Dragging the window while a flooded child ignored input stalled the UI thread's synchronous resize FFI call until the write unblocked (the codebase had already learned this exact lesson for echo detection via the dup'd `echo_fd`, but resize wasn't fixed). Resize now ioctls `TIOCSWINSZ` directly on the dup'd fd — no lock, same SIGWINCH semantics — with a non-blocking `try_lock` handle fallback for terminals without the dup'd fd (a skipped winsize update self-corrects on the next layout pass). 77 chau7_terminal tests, 2202 package tests green.
- **PTY: Final Output Burst Of A Short-Lived Command Is No Longer Truncated On HUP**: When a child wrote a large final burst and exited, the shared reader pool's POLLHUP handler latched the entry closed after at most one 8KB read that cycle — macOS PTYs return kernel-buffered data after HUP, so anything beyond that single read was silently lost (truncated `cat`/`ls` output from fast commands). The HUP path now loop-reads until EOF (bounded at 4MB as a runaway guard), routing chunks through the same backpressure-retained channel path; the pollfd-rebuild loop now also flushes retained bytes for *closed* entries (previously they were skipped before the flush, stranding the bytes) and sends `Closed` only after the data, preserving ordering. A regression test pins a 64KB burst + immediate exit arriving intact. 77 chau7_terminal tests, 2202 package tests green.
- **Rendering: Fully Occluded Windows Stop Live Rendering**: The polling policy considered only `isVisible`/`isMiniaturized` — but `NSWindow.isVisible` stays true for a window completely covered by other windows, so the selected tab's event drain kept syncing the full grid and presenting GPU frames at up to ~15fps (scroll-storm mode) for pixels nobody could see. `VisibleTerminalPollingContext` now carries `isWindowOccluded` (from `window.occlusionState`), and the policy demotes occluded windows to the shared 1Hz background drain — the existing occlusion-state window notification already re-runs the policy on change, and the re-expose path already forces a grid sync + immediate poll, so content is fresh the moment the window is revealed. Shell bootstrap still overrides occlusion (first-output detection stays fast). 2 new policy tests; 2202 package tests green.
- **Metal: Display Scale Changes Reconfigure Rendering Immediately**: Nothing in the render path observed backing-property changes — `scaleFactor` and `metalLayer.contentsScale` were captured at font configuration and re-checked only on tab switch or explicit font change, and the layer's initial scale was seeded from `NSScreen.main` (not necessarily the window's screen). Dragging a window between Retina and non-Retina displays rendered blurry (1x atlas on 2x display) or oversampled glyphs until the user happened to switch tabs. `OptimalMetalView` now overrides `viewDidChangeBackingProperties`, corrects the layer's `contentsScale` from the window's actual screen, and notifies the coordinator — which reconfigures the font/atlas at the new scale (signature-gated, so no-op when the scale didn't change) and forces a full-refresh redraw. 2200 package tests green.
- **Metal: Glyph Rasterization Is Clipped To Its Atlas Slot**: `rasterizeGlyph` and the ligature path drew via `CTLineDraw` into the shared atlas bitmap with no clip — only 2px of padding separates slots, so any glyph that exceeds its cell-sized slot (combining-mark stacks, italic overhang, oversized fallback-font glyphs, emoji, ligature swashes) painted into *neighboring glyphs' cached pixels*, corrupting them on screen until the next atlas reset. Both raster paths now `context.clip(to:)` the slot rect inside their existing `saveGState`/`restoreGState` pairs. Also replaced the one remaining `CTLineGetGlyphRuns(...) as! [CTRun]` force-cast in `lookupLigature` with the type-checked `Self.runs(from:)` helper the other path already uses. 2200 package tests green.
- **Metal: CPU Writes Can No Longer Race In-Flight GPU Frames, And GPU Failures Force A Redraw**: The renderer's instance buffer, uniform buffer, and glyph atlas were rewritten by the CPU on every draw with zero in-flight synchronization — no semaphore, no fence — while `maximumDrawableCount = 3` and back-to-back encode paths (immediate draw + vsync draw on tab switch) let previously committed frames still be reading those exact resources on the GPU. Classic cause of nondeterministic mixed-glyph/wrong-color frames under load. A one-deep in-flight gate now admits a single frame's GPU work at a time (the dirty-row incremental update model keeps its single buffers; terminal frames are sub-millisecond on the GPU and draws are vsync-coalesced, so the gate is effectively free), with balanced signal on every early-return path and a 100ms timeout that skips the frame if the GPU wedges. The completed handler now also observes `status == .error` (GPU fault, device lost, discarded submission) — previously ignored, stranding the view on a stale frame because the failed frame had already consumed its render request — and forces a full-refresh redraw via the coordinator. 2200 package tests green.
- **FFI: Hostile Coordinates And Thread-Spawn Failure Can No Longer Kill The App**: With `panic = "abort"` (the right call for FFI), any reachable Rust panic kills every tab. Two reachable sources hardened: (1) `selection_start`/`selection_update` cast an FFI-provided `col: i32` straight to `usize` — a negative col became a ~1.8e19 `Column` index handed to alacritty's `Selection`. Both now clamp col/row to the live grid bounds (including negative scrollback rows) via a shared `clamped_selection_point`; a new test drives `i32::MAX`/negative coordinates through selection without crashing. (2) The shared PTY reader-pool thread spawn used `.expect()` — under resource exhaustion that aborted the app during terminal creation. Spawn failure now leaves the pool in a reported-dead state, and terminal creation fails cleanly (closing its fd) so the UI shows the creation-failure error card instead of the process dying. 76 chau7_terminal tests, 2200 package tests green.
- **Shell: Bash Integration Actually Reaches Interactive Bash (argv + cwd wired through FFI)**: `shellArguments()` — which returns `--rcfile <integration>/.bashrc` for bash — had zero callers, and the Rust spawn built `CommandBuilder::new(shell)` with no argv and no working directory. Interactive bash never sourced Chau7's integration bashrc (`BASH_ENV` only applies to non-interactive shells), silently losing OSC 7 cwd tracking, exit-status reporting, repo/branch detection, and start-directory honoring for bash users; and every shell inherited the app's cwd (often `/` under Finder), making start-dir depend entirely on rc-file `cd`. A new `chau7_terminal_create_with_launch` FFI entry point (optional symbol — older dylibs degrade gracefully with a logged warning) carries shell argv and an explicit cwd into `Chau7Terminal::new_with_launch`; the view plumbs `configureShellArguments`/`configureWorkingDirectory` from the session's `shellArguments()` and `CHAU7_START_DIR`. zsh/fish keep their env-based mechanisms (argv stays empty). A Rust test pins that argv and cwd reach the child (`/bin/sh -c` + pwd round-trip); 75 chau7_terminal tests and 2200 package tests green.
- **Settings: iCloud Sync No Longer Blindly Clobbers Newer Local Settings**: The `didChangeExternallyNotification` handler imported whatever blob iCloud delivered — whole-blob last-writer-wins across ~100 properties with no timestamp, no version check, and hardcoded-default resets for fields the blob didn't carry. Two Macs editing different settings clobbered each other, and importing a blob from an older app version reset newer settings to defaults (`appTheme = .system` et al.). Three fixes: (1) every export now stamps `exportedAt`, and the sync handler applies a blob only if it's strictly newer than what this Mac last pushed/applied (pre-timestamp blobs keep legacy behavior); (2) `exportVersion` — written since v1 but never read — is now enforced: blobs with a newer format version are refused outright instead of partially decoded-and-resaved (which silently destroyed unknown fields); (3) absent optional fields keep their current local value instead of resetting to hardcoded defaults (theme, language, URL handler, polling cap, dangerous-command config, AI detection rules, notification rate limits/conditions). 2 new tests pin the timestamp stamping and version refusal; 2200 package tests green.
- **History: `clearOlderThan` No Longer Causes Trim To Delete Valid Records**: `PersistentHistoryStore.clearOlderThan` deleted rows but never decremented the in-memory `cachedCount`, so the next `trimIfNeeded` computed a phantom excess from the inflated count and deleted that many *valid oldest* records — in the worst case (clear-then-insert) the brand-new record itself. The count now decrements by `sqlite3_changes`. Separately, `insertSync`/`importJSON`/`clearOlderThan`/`totalCount` ran on the caller's thread while the async insert path mutated `cachedCount`/`suppressTrim` on `dbQueue` — the SQLite connection is FULLMUTEX-safe but the Swift ivars are not. Every mutator now routes through `dbQueue` (a shared `insertLocked` core; `importJSON` wraps its whole BEGIN/COMMIT batch). Also fixed the error-path crash candidate: `sqlite3_open_v2` failure logged via `sqlite3_errmsg(db!)` — NULL handle on OOM crashed inside the error handler itself. 3 new regression tests (over-trim after clear, cutoff retention, import batch trim); 2198 package tests green.
- **Terminal: Outright Creation Failure Shows An Error Card Instead Of A Blank Tab**: When `RustTerminalFFI` creation failed (dylib missing/unbindable, or `chau7_terminal_create` returning null on PTY/shell-spawn failure), the only signal was a log line — the user got a permanently dead blank tab, and after 5 seconds the *misleading* "Shell initializing…" indicator appeared for a terminal that could never produce output. The failure path now: classifies the cause (`engineUnavailable` vs `spawnFailed`), bails before arming the slow-startup timeout, resets `isTerminalStarted` so retry is possible, and fires a new `onTerminalCreateFailed` callback that drives a visible error card (warning icon, cause-specific guidance, Retry button) in the overlay — localized in all five languages. Related hardening: `systemDefaultShell()` now verifies the passwd shell binary actually exists and is executable, falling back to `/bin/zsh` — a deleted Homebrew shell in passwd no longer yields blank tabs. 2195 package tests green.
- **Restore: Bundle Swap Is Atomic And Manifest Corruption Is Logged**: `persistCurrentBundle` swapped the `current` bundle directory with delete-then-move — a crash or kill between the two calls left *no* bundle at all, silently degrading the next restore to the scrollback-stripped index. The swap now uses `FileManager.replaceItemAt` (safe-save semantics: the old bundle stays in place until the new one takes over), falling back to a plain move on first save. Additionally, the manifest and sidecar decodes were bare `try?`, making a corrupt manifest indistinguishable from "no bundle" in the logs (a Persist-convention violation on a launch path); they now route through `Persist.loadLogged`/`decodeLogged` with explicit integrity-mismatch logging, so a restore that falls through to a weaker source says why. 2195 package tests green.
- **Restore: Freshest Source Wins Between The File Bundle And The UserDefaults Index**: Restore unconditionally preferred the file bundle whenever one existed. If `persistCurrentBundle` failed for hours (disk full, sandbox, I/O error) while the scrollback-stripped UserDefaults index kept saving every 30s, the next launch silently restored the *stale* bundle — old tabs, old directories, old AI sessions — because existence, not freshness, decided the source. Every save cycle now stamps one fresh `saveToken` onto both the index and the bundle manifest, and restore compares them via a new pure `RestoreSourceArbiter`: token equality → bundle wins (full scrollback); index newer → the bundle is skipped with a warning and the index chain restores instead. Token comparison — not `savedAt` timestamps — is deliberate: unchanged-content saves skip rewriting sidecars (so `savedAt` legitimately lags), and the short-circuit path now refreshes the manifest's token in place. `restoreAdditionalWindows` uses the same arbitration as the primary window, closing the mixed-source window-partition gap. Pre-token state keeps the historical bundle-first behavior. 4 arbiter tests + 1 bundle-store token-refresh test; 2195 package tests green.
- **Quit: Termination No Longer Persists A Stale Snapshot When Anything Changed**: The quit path reused the last autosave's window snapshot whenever it was less than 35 seconds old — and since the autosave interval is 30 seconds, that condition was true on essentially *every* clean quit. Any tab created, renamed, re-colored, moved, cd'd, split, or AI session started in the final ≤30s before quitting was silently lost, with survival decided purely by timer phase. Reuse is now additionally gated on a cheap structural fingerprint (`OverlayTabsModel.liveStateSignature`: tab identity/order, titles, colors, selection, repo group, pane layout, directories, AI session identity — no FFI calls, no scrollback capture): if anything observable changed since the last save, termination collects fresh state. The cached snapshot now only ever skips re-capturing *scrollback content* (the expensive part the cache was built to avoid), bounding worst-case staleness to ≤35s of terminal output in otherwise-unchanged sessions. 2190 package tests green.
- **Restore: Duplicate Tab IDs Can No Longer Survive Multi-Window Restore**: Two gaps let the same saved tab restore twice and then *re-persist* as two tabs forever (the duplicated-window cascade incident class). First, `hydrateRestorableTabs` had no within-window uniqueness check — a corrupt/merged snapshot carrying the same tab twice hydrated both copies. Second, `restoreAdditionalWindows` skipped an additional window only when >50% of its tab IDs overlapped window 0 — a 3-tab window sharing 1 tab restored both copies of the shared tab, poisoning `TabRoutingIndex`/`TerminalControlService` routing and notification targeting. Both layers now enforce first-occurrence-wins per tab: hydration drops within-window duplicates, and a new pure `WindowStateRestorePlanner.claimTabs(alreadyClaimed:windows:)` policy claims every tab ID across all restored windows so later windows keep only their unique tabs (a fully-duplicated window restores nothing and is skipped). Dropping rather than re-minting converges past duplication incidents back to a single copy instead of preserving two identical tabs. 5 new planner tests pin the claim semantics; 2190 package tests green.
- **Persistence: Duplicate Keys In Persisted Data No Longer Crash The App**: Six `Dictionary(uniqueKeysWithValues:)` builds were fed by data that can legitimately contain duplicate keys — `uniqueKeysWithValues` traps on the first duplicate. The dangerous ones: restore's pane-state merge keyed by `paneID` decoded from disk backups (a corrupt/merged backup crashed restore), tab hit-testing keyed by tab UUID (duplicate IDs after a bad restore crashed right-click handling), `KnownRepoIdentityStore`'s rootPath-keyed merge (the load path never deduplicated decoded data even though `restore()` did — now it does, plus a max-count cap on load), the keyboard-shortcuts conflict map keyed by persisted `action` strings, the breadcrumb-store `mapKeys` helper (an arbitrary key transform can collide), and the usage monitor's provider map (lowercasing can collapse "OpenAI"/"openai"). All six now use first-wins `uniquingKeysWith:`; compile-time-static catalogs keep the trapping form deliberately (fail-fast at launch on bad static data). New `KnownRepoIdentityStoreTests` (3 tests) pin dedup-on-load, duplicate-tolerant merge, and the load cap. 2185 package tests green.
- **Proxy: Prompt-Injection Session Events No Longer Block The Main Thread**: `ProxyManager.recordPromptInjectionSessionEvent` — called from `handleInputLine` on the user-typing path — built a URLSession task and then `DispatchSemaphore.wait`ed up to 750ms on `@MainActor` for the local proxy's HTTP response. A slow or wedged proxy froze typing for up to 0.75s per detected session event, stacking under bursts. The call is now fire-and-forget: encode on main (cheap), POST via `await URLSession.shared.data(for:)` in a detached utility task, log non-2xx/transport failures. No caller ever consumed the returned Bool, so the synchronous result was pure cost. 2182 package tests green.
- **Dashboard: `AgentDashboardModel` Internal State Is Queue-Confined**: The agent dashboard's poll cycle (`refresh()`) ran on a global concurrent queue and mutated `fileTrackers`/`journalCursors`/`pollCount`/`currentPollInterval` while the main thread mutated the same dictionaries from `startPolling()` and the git-commit completion callbacks (`fileTrackers.values.forEach { $0.reset() }`), and the companion-plan refresh read main-mutated observable properties off-main. Unsynchronized `Dictionary` mutation across threads is memory-unsafe — nondeterministic corruption/crash under multi-agent load. All tracker/cursor/poll state is now confined to a dedicated serial `refreshQueue` (the timer fires there; commit actions snapshot file lists there; tracker resets hop there), the timer itself is main-confined with reschedules hopping to main, and the companion-plan dedup compares against queue-confined shadow values instead of the main-thread observables. 2182 package tests green.
- **FFI: Environment Marshalling No Longer Uses Escaped Buffer Pointers**: The env-aware terminal constructor collected `withUnsafeBufferPointer { $0.baseAddress }` results into arrays and used them *after* the closures returned — Swift only guarantees those pointers inside the closure, so every terminal creation handed `createWithEnv` pointers that were valid by accident of `ContiguousArray`'s current heap layout (a stdlib/compiler change could turn this into reading freed memory and copying garbage into the child's environment). Keys/values are now `strdup`-duplicated into C-allocated buffers freed by a `defer` after the FFI call, making the lifetime explicit and correct by construction.
- **FFI: `chau7_terminal_resize` No Longer Creates `&mut` Aliasing UB**: The resize entry point reconstructed a `&mut Chau7Terminal` from the raw pointer while drain threads concurrently held `&Chau7Terminal` for `poll_events`/`debug_state` — simultaneous `&mut T` + `&T` is undefined behavior by Rust's aliasing rules regardless of inner mutexes, and the plain `u16` `cols`/`rows` fields it wrote were read unsynchronized by `debug_state` on the drain thread (resize-during-streaming-output is a routine scenario: drag the window while a build runs). `Chau7Terminal::resize` now takes `&self` — everything it touches was already behind `pty_handle`/`term` mutexes — and `cols`/`rows` become `AtomicU16`, so the FFI shim takes a shared reference like the other 67 entry points. A new `resize_is_safe_against_concurrent_shared_access` test exercises resize racing `debug_state` across threads (74 chau7_terminal tests green).
- **Tests: Ungated `NotificationActionExecutorTests`, `NotificationHistoryTests`, `NotificationMultiWindowTests`**: All three notification test files were sitting behind `#if !SWIFT_PACKAGE` so they didn't compile under `swift test` or under `xcodebuild` against the SwiftPM-generated workspace. `NotificationActionExecutorTests` additionally had a pre-existing compile error — `MockDelegate.styleTab` was missing a `return` on the `styleResult` line — that had never been caught because the file was never compiled. Plus one test (`testStyleActionReportsSuccessWhenDelegateStylesExplicitTab`) was missing `delegate.existingTabs.insert(tabID)` — without it the `resolveLiveStyleTabID` gate sees the tab as non-existent and falls through to a session-recovery path that fails for the no-session event. `NotificationHistoryTests` was missing `throws` on its test method (it called `try XCTUnwrap`). All three files ungated; build errors fixed; **18 additional notification tests now run under SwiftPM** (9 executor integration, 1 history lifecycle, 8 multi-window subtitle/body), bringing the package total to 2182. The other 47 gated test files (`AppDelegateTests`, `OverlayTabsModelTests`, `TerminalSessionModelTests`, etc.) remain gated — they reference type names that don't exist in the current Sources (`SessionConfig`, `AgentBackend`, `MCPTabContext`, etc.), pre-existing breakage from prior refactors that's not in this track's scope.

### Changed

- **Notifications: Eliminated `NotificationManager.shared` and `NotificationActionExecutor.shared`**: Both singletons are gone. A new **`NotificationServices`** class is the composition root — `init()` constructs a `NotificationActionExecutor`, a `NotificationManager(executor:)`, and wires them via a `NotificationPublishing` protocol (manager conforms; executor holds a `weak var publisher` so the showNotification handler routes through the manager's authorization + AppleScript fallback chain). The manager takes the executor via constructor injection; the executor's environment carries the publisher slot directly. `AppModel` holds an optional `let notifications: NotificationServices?` injected via its init's new `notifications:` parameter (default nil so tests construct `AppModel()` without spinning up the notification stack); production `Chau7App.init` constructs one and injects. `NotificationServices.current` is a `nonisolated(unsafe)` service-locator slot populated at app startup for view-layer callsites (status bar, settings views, debug console) that can't easily reach `AppModel`. All 23 in-tree `.shared` callsites migrated: 3 to `appModel.notifications?.*`, 6 to internal injected references (executor inside manager, publisher inside executor), 2 to startup wiring, 2 to `NotificationServices.current?.*` (settings views), 5 to `current?.*` (status bar / runtime / overlay / debug console / feature settings). The pre-existing gated `NotificationActionExecutorTests` migrated to constructing a fresh `NotificationActionExecutor()` per test instead of reaching into `.shared`. A new `NotificationServicesTests` suite (5 tests) pins the composition contract: executor.publisher === manager, manager conforms to NotificationPublishing, each construction is independent, the `current` slot is settable, and the publisher is held weakly so a released services bundle frees the manager. 2164 package tests stay green.

### Changed

- **Notifications: `NotificationDeliveryHost` Protocol + Single Injection Point**: The five mutable closure properties on `NotificationManager` (`tabTitleProvider`, `repoNameProvider`, `activeTabChecker`, `tabResolver`, `strictTabResolver`) — all of which were already routing to `TerminalControlService` at the wire-up site — collapse into one `NotificationDeliveryHost` protocol with five `notification*`-prefixed methods. The manager holds one `weak var host: NotificationDeliveryHost?` injected via `setHost(_:)` instead of five separately-set closures. `TerminalControlService` conforms via a thin extension that forwards each `notification*` selector to its existing tab API. The protocol selectors use the `notification*` prefix specifically to avoid colliding with `TerminalControlService.resolveTabID(for:strictSession:)`'s defaulted argument (which would have shadowed a same-named protocol requirement). App-level wire-up at `Chau7App.swift` shrinks from 5 closure assignments to one `setHost(TerminalControlService.shared)` call. A new `NotificationDeliveryHostTests` suite (3 tests) covers a stub conformer plus compile-time pins on the protocol method names and the TCS conformance. 2159 package tests stay green.

### Changed

- **Notifications: Action-Type Handler Registry**: `NotificationActionExecutor` shrinks from 1456 → 210 LOC. The 24-case action switch + 24 inline `executeXxx(_:)` private methods + their shared state (`activeTimers` for time-tracking, `flashWindow` for flashScreen, `speechSynthesizer` for voiceAnnounce) all extract into per-category handler files under `Sources/Chau7/Notifications/Handlers/`: BasicActionHandlers (6), AutomationActionHandlers (3), IntegrationActionHandlers (3), DevOpsActionHandlers (3), ProductivityActionHandlers (4), AccessibilityActionHandlers (3), TimeTrackingActionHandler (1 shared across 3 types). A new **`NotificationActionHandler`** protocol drives them all: `var supportedActionTypes` + `func execute(payload:environment:)`. **`NotificationActionRegistry`** maps every `NotificationActionType` case to a handler instance, **`ActionPayload`** wraps event + config + the existing interpolate/configValue/env-var helpers, and **`ActionEnvironment`** routes the delegate weakref + styleCoordinator + the "dispatch a notification" closure. Stateful handlers (FlashScreen, VoiceAnnounce, TimeTracking) carry their state internally — the executor no longer owns it. The cross-handler shell-out helpers (`runProcessSync`, `runProcessAsync`, `appendToFile`) lift into `NotificationActionRuntime` so handlers in their own files can reach them. Public API of the executor is unchanged. Adding a new action is now strictly additive: one handler type + one registry entry. A new `NotificationActionRegistryTests` suite (3 tests) pins the registry-completeness contract: every `NotificationActionType` case must have a registered handler (build-failure guarantee on enum extension), every handler covers its declared `supportedActionTypes`, and the time-tracking handler is shared by all three of its type keys so `activeTimers` is genuinely shared. 269 notification + 2156 package tests stay green.

### Fixed

- **Notifications: Action Shell-Outs Force-Kill Hung Scripts**: The `runScript` action's timeout used to call `process.terminate()` (SIGTERM) and walk away — a user script that traps SIGTERM (or is blocked on uninterruptible I/O) would ignore that and hang past the user's configured timeout, holding pipes open. A new shared `ProcessRunner.terminate(_:label:gracePeriod:)` helper sends SIGTERM, polls for up to `gracePeriod` seconds (default 3s), then escalates to `kill(pid, SIGKILL)` if the process is still alive. `runScript`'s timeout closure now routes through it; a new `ProcessRunnerTests` suite (3 tests) pins the contract: already-exited processes return true immediately, SIGTERM-honoring processes exit cleanly, trap-immune CPU-bound loops are forcibly killed by the SIGKILL fallback.
- **Notifications: Outbound HTTP Actions No Longer Share `URLSession.shared`**: The webhook / Slack / Discord actions used `URLSession.shared.dataTask(...)` with the default global session, no explicit timeouts, and no cookie isolation — a slow webhook responder could hold a `shared` connection open for 60+ seconds. They now route through `NotificationActionHTTP.session`, a dedicated **ephemeral** `URLSession` with `timeoutIntervalForRequest = 15`, `timeoutIntervalForResource = 30`, `httpMaximumConnectionsPerHost = 6`, and `httpCookieStorage = nil` so webhook endpoints can't pollute the shared cookie storage. Surface unchanged; bad endpoints now fail fast.
- **Notifications: Explicit-Tab Rebind No Longer Drops `repoPath`**: When an authoritative event arrived with an explicit `tabID` that the session-resolver corrected to a different tab, `NotificationEventPreparation.rebindAuthoritativeExplicitTabIfNeeded` re-built the `AIEvent` field by field and silently dropped `repoPath` (the only field missing from the manual rebuild). Per-repo event filtering downstream depends on `repoPath`, so this was a latent bug in the explicit-tab correction path. The rebuild now routes through a new `AIEvent.replacingTabID(_:)` helper that preserves every field, and a regression test pins the contract.

### Changed

- **App Events: `AppEventEmitter` Filters `UserDefaults.didChangeNotification`**: The emitter used to rebuild every scheduled/inactivity/memory timer on every `UserDefaults.didChange` notification — that observer fires on every preference write across the app, not just `appEventConfig` mutations. The observer now compares the freshly-read `AppEventConfig` against the last-observed config (both are `Equatable`) and only tears down + rebuilds timers when the AI event config actually changed. The hot path for an unrelated settings write becomes one dict lookup + one equality check instead of cancelling N `DispatchSourceTimer`s and rescheduling them.
- **Notifications: `NotificationDeliveryPolicy` Owns The Four Time-Windowed Suppression Maps**: The four mutable dictionaries `recentAuthoritativeEvents` / `recentRepeatedAttentionEvents` / `recentClosedSessionEvents` / `routingRetryCounts` that drove suppression decisions inside `NotificationManager` lift out into a dedicated **`NotificationDeliveryPolicy`** type that returns `Verdict.pass | .drop(reason:) | .scheduleRetry(delaySeconds:attempt:)` per step. The manager's `processEvent` collapses from a 245-line interleaving of five suppression policies + four registration calls + the pipeline dispatch into a clean loop over the policy's verdicts followed by the pipeline dispatch. `pruneAuthoritativeEvents`, `scheduleRoutingRetryIfNeeded`, `registerAuthoritativeEventIfNeeded`, `registerClosedIdentityIfNeeded`, `registerRepeatSuppressionIfNeeded` all delete from the manager and become thin method calls on `deliveryPolicy`. A new `NotificationDeliveryPolicyTests` suite (10 tests) covers each verdict path (routing retry consume / exhaust / no-identity drop, post-close suppression after finish, fallback-shadow drop after authoritative, repeat suppression after registration, and `reset()`). 258 notification tests stay green; the integration path is still covered by `NotificationManagerTimingTests` through the manager.
- **Notifications: `StyleTabCoordinator` Owns The styleTab State Machine**: The styleTab action's ~250-line retry/recovery state machine (live-tab lookup, deferred-retry scheduling, auto-clear timer management, redundant-style-re-apply suppression, plus three keyed-by-tabID dictionaries `lastAppliedPreset` / `pendingStyleClears` / `pendingStyleRetries`) lifts out of the 1456-line `NotificationActionExecutor` into its own `StyleTabCoordinator` type. The executor's `delegate` `didSet` forwards changes to the coordinator; `executeStyleTab(_:)` becomes a one-line delegation to `styleCoordinator.apply(event:config:)`; `cancelPendingStyleWork(tabID:sessionID:)` is now a thin delegate. Public API of the executor is unchanged. `NotificationActionExecutor.resolveAutoClearTabID` static moved to `StyleTabCoordinator.resolveAutoClearTabID`; the two test callsites (gated `NotificationActionExecutorTests`) updated. A new ungated `StyleTabCoordinatorTests` suite (7 tests) covers the static helper, the redundant-re-apply suppression, and the failure-attribution paths so the coordinator has SwiftPM-level test coverage too. 248 notification tests stay green.

### Fixed

- **Settings: Resizing No Longer Drops Or Clips The Settings Content**: The settings window now uses smaller, consistent AppKit/SwiftUI minimum sizes, a balanced split view, wrapping sidebar rows, and adaptive settings rows that fall back from two-column layout to stacked label/control layout under narrow widths or longer localized strings. Shared setting controls, action rows, hints, shortcuts, search results, custom AI detection rows, and Font & Colors custom-font controls now wrap with localized accessibility labels instead of disappearing during resize.
- **Settings: Launch At Login No Longer Relaunches Chau7 Immediately**: Enabling Launch at Login now writes the user LaunchAgent plist for the next macOS login without bootstrapping/loading it in the current session. The plist still uses `RunAtLoad` so login-time launch works, but toggling the setting no longer starts a second Chau7 process. Disabling removes the plist without unloading the current app session.
- **Side-Panel Editor Actually Has Its IDE Features**: The text editor opened from the side panel (⌥⌘E) was wired to a bare `NSTextView` instead of `EnhancedEditorView`, so users got no line numbers, no syntax highlighting, no bracket matching, no auto-indent, and no go-to-line — despite all of those being implemented and listed as shipped. The side panel now uses `EnhancedEditorView`, language is detected from the file extension, scroll-to-line on file open works through a new `scrollToLine`/`onScrollHandled` plumbing, and per-language regex sets are compiled once and cached so highlighting is cheap on every keystroke. A latent `String.count`/UTF-16 range bug in the highlighter that would silently skip parts of documents with non-BMP characters is fixed at the same time.
- **"Don't Save" Now Actually Doesn't Save**: Closing a dirty editor via the X button showed a Save / Don't Save / Cancel dialog, but the controller's pane-removal path then called `flushEditorBeforeClosing` and silently re-saved the dirty content even when the user had picked "Don't Save" — and ⌃⌘W bypassed the dialog entirely. The save/discard/cancel prompt is now hosted on `SplitPaneController.closePane(id:)` itself, so the X button and ⌃⌘W share one prompt path. "Don't Save" now discards the in-memory edits via a new `TextEditorModel.discardPendingChanges` that also cancels the pending auto-save debounce work item so it can't resurrect the change a second later. Auto-save-enabled editors (`.chau7/sessions/<tab>/note.md`, `plan.md`) still flush silently on close — those files were continuously saving anyway, so a confirmation prompt would be noise for an action the user already opted into.
- **Markdown Runbook "Run All" No Longer Paste-Bombs The Shell**: The Run All button on a markdown runbook fired every fenced code block with a fixed 0.5s stagger, so a first command that took longer than 0.5s would have its output interleaved with the next command being typed — a paste-bomb that ran commands out of order. Run All is now a poll-gated queue: each block waits for its run state to leave `.running` (succeeded or failed) before the next block is sent. A block that never reports a terminal state (e.g. no shell session attached) stops the queue after ~60s instead of stalling forever, and the duplicate Run All implementations in the header bar and the runbook view callback collapsed into one path on `TextEditorModel`.
- **Markdown Runbook Stops Re-Parsing On Every Code-Block Tick**: `MarkdownRunbookView.sections` re-parsed the entire file inside the `body` computed property, so each code-block state transition (running → succeeded recolouring a border) walked the full markdown again — wasted work that scaled with runbook length. The parse output is now cached in `@State` and refreshed via `.task(id: content)`, so only an actual content edit triggers a reparse; code-block state ticks reuse the cached sections.
- **⇧⌥⌘E Opens The Editor Instead Of Silently Failing**: "Append Selection to Editor" used to log a warning and drop the selection when no editor pane was open, making the shortcut feel broken. The controller now opens a text editor on demand (using the same untitled-with-session-note attach plumbing as a fresh ⌥⌘E), waits briefly for the attached note's load to settle, and then appends the captured selection — so the first ⇧⌥⌘E in a tab actually produces a visible result.
- **Syntax Highlight Cache Stops Evicting Hot Lines**: `SyntaxHighlighter.shared` claimed to use an LRU cache but actually evicted via `Dictionary.keys.prefix`, whose order is unspecified — meaning the very lines you were highlighting on screen could get evicted on the next burst, defeating the cache and causing repeated regex work for unchanged terminal output. Swap the backing store to `NSCache`, which is a real bounded LRU with cost-based eviction and an OS-pressure hook, and drop the now-unneeded serial cache queue around it (`NSCache` is already thread-safe).
- **Bracket Matching No Longer Allocates A `[Character]` Per Keystroke**: `EditorCoordinator.findMatchingBracket*` materialised a full `Array(text)` from the document on every cursor move (and every keystroke) just to do indexed lookups — O(n) work and a full copy for each tick. The scan now walks `NSString` UTF-16 code units in place, the bracket-pair tables are keyed on `unichar` so lookups don't round-trip through `Character`, and the pure scans are exposed `static` for direct unit testing.
- **`SavedSplitNode` Snapshots Carry A Schema Version**: Persisted split-pane trees had no version field, so a future Chau7 binary that adds a new pane kind (e.g. a notebook pane) would silently round-trip a snapshot through an older binary that mis-decoded the unknown parts. `SavedSplitNode` now writes `version` (currently 1) and refuses to decode snapshots with a version newer than the running binary supports — the upstream restore caller falls back to a default layout instead of silently mis-shaping the tree. Pre-versioned snapshots already on disk decode as version 1 with no migration needed.
- **Diff Viewer Explains Empty Hunks On Binary And Rename Diffs**: The unified-diff parser dropped `Binary files differ`, `rename from`, and `rename to` markers on the floor, so binary changes and pure renames rendered as a green-checkmark "No changes" panel even though git was clearly reporting a change. `DiffViewerModel.parseUnifiedDiff` now returns a `DiffSummary` (`.content` / `.binary` / `.renamed(from:to:)`), and the empty-state panel in the diff pane reads the summary to show "Binary file" or "File renamed: old → new" instead of pretending nothing happened.

### Changed

- **Repository Pane Types Split Out Into Their Own File**: The supporting value types backing the Repository pane (`FileStatus`, `FileChangeType`, `CommitEntry`, `StashEntry`, `BranchDetail`, `DiffStat`, `TurnSummaryInfo`) used to live at the end of the 1000-line `RepositoryPaneModel.swift`. They're now in `RepositoryPaneTypes.swift`, a no-behavior-change scaffolding step toward separating Status / Commit / History into their own `@Observable` sub-states so a history-search bump doesn't invalidate the status section. The structural `@Observable` split is intentionally a follow-up — the model and view both need to move together for it to be safe.
- **Side-Panel Infrastructure (Phase 0 of A+ Refactor)**: Introduce `MainScheduler`, `Polling`, and `Dialogs` protocols in a new `Sources/Chau7/Infrastructure/` folder. `SplitPaneController` and `TextEditorModel` now inject `Dialogs` and `MainScheduler` (defaulted to `SystemDialogs()` / `SystemMainScheduler()` in production). The two hand-rolled `DispatchQueue.main.asyncAfter`-recursion polling sites added during the side-panel review — the markdown runbook sequential runner and the deferred-append after editor-load — collapsed into one shared `Polling.untilTrue(on:every:attempts:predicate:onSettled:onTimeout:)`. The close-time `NSAlert`/`NSSavePanel` are now behind `Dialogs.confirmCloseDirtyEditor()` / `runSaveAsPanel(defaultName:)`, so the three branches of the close path are unit-driveable end-to-end against a `FakeDialogs` instead of needing a live AppKit modal loop. No user-visible change.
- **Side-Panel `PaneNode` Protocol (Phase 1a of A+ Refactor)**: Introduce `protocol PaneNode { var id: UUID; var kind: PaneType; var hasUnsavedWork: Bool; func dispose() }` and six concrete wrappers (`TerminalPane`, `TextEditorPane`, `FilePreviewPane`, `DiffViewerPane`, `RepositoryPane`, `DashboardPane`) holding the existing models. Each wrapper owns the contract that previously lived in copy-paste branches of the `SplitNode` switches: `TerminalPane.dispose()` closes the PTY, `TextEditorPane.hasUnsavedWork` mirrors `editor.isDirty`, the rest return the protocol defaults. Phase 1b migrates `SplitNode` to `.leaf(any PaneNode)` and collapses the ~17 hand-rolled 7-case switches into 2-case ones; this commit is just the protocol + conformers + contract tests, with no behavior change yet.
- **`SplitNode` Migrates To `.leaf(any PaneNode)` (Phase 1b of A+ Refactor)**: The 7-case enum (`.terminal` / `.textEditor` / `.filePreview` / `.diffViewer` / `.repositoryPane` / `.dashboard` / `.split`) collapses to a 2-case enum (`.leaf(any PaneNode)` / `.split`), and the ~17 hand-rolled traversal switches that branched per-kind are replaced by three visitor primitives — `collectLeaves`, `findLeaf`, `walkLeaves` — that the existing accessors (`allPaneIDs`, `allTerminalIDs`, `findFirstEditor`, `firstPaneID(ofType:)`, `paneType(for:)`, etc.) call into. The view dispatch in `SplitPaneViews.SplitNodeView` similarly collapses to a single `.leaf` case that branches on the pane's concrete type via `case let p as TerminalPane`. Adding a new pane kind is now a `PaneNode` conformance + one view case + one `fromSavedNode` case, instead of touching every accessor across the tree. No user-visible behavior change; persistence wire format unchanged.
- **Per-Pane Persistence (Phase 1c of A+ Refactor)**: `PaneNode` gains `func savedRepresentation() -> SavedSplitNode`, and each of the six conformers implements it inline alongside its other contract methods. `SplitNode.savedRepresentation` collapses to a one-liner that delegates to `pane.savedRepresentation()`, replacing the central 6-case encode switch. Adding a new pane kind is now strictly additive on the encode side — define the conformer, override the method, and no central switch needs editing. The decode side still routes through `SplitNode.fromSavedNode` because it needs a factory keyed on the persisted `kind` tag; Phase 6 will lift that into a registry to complete the symmetry. Wire format unchanged, 32 existing pane-suite tests stay green plus a new 7-test `PaneNodePersistenceTests` suite pinning each leaf's encoded shape.
- **Side-Panel Controller Decomposition (Phase 2 of A+ Refactor)**: Two responsibility clusters peeled off `SplitPaneController`. (a) **`PaneCloseConfirmer`** owns the close-time `save / dontSave / cancel` dialog policy — the controller now constructs one with the injected `Dialogs` and asks `confirmCloseDirty(editor) -> .proceed / .abort` instead of inlining the NSAlert branching. The save branch handles file-backed save, attached-session-note save, and the Save As fallback in one place. (b) **`SessionNoteCoordinator`** owns the `.chau7/sessions/<tabID>/note.md` path math, disk-existence check, and idempotent "prepare parent + empty file" step. The controller's `attachedSessionNotePath`, `attachUntitledSessionNoteEditorsIfPossible`, `saveUntitledEditorToAttachedSessionNote`, `restoreAttachedSessionNoteIfNeeded`, and `resolvedTextEditorFilePath` all collapse to thin delegations. Both extractions get focused unit-test suites (`PaneCloseConfirmerTests` 5 tests, `SessionNoteCoordinatorTests` 4 tests) — testable without spinning up a controller — and the existing `AttachedSessionNoteTests` / `CloseDialogWiringTests` / `CloseDirtyEditorPolicyTests` continue to cover the integration path. No user-visible change.
- **`TextEditorModel` Decomposition (Phase 3 of A+ Refactor)**: Two more responsibility clusters peeled off the editor model. (a) **`RunbookCodeBlockTracker`** — the markdown-runbook state machine + sequential runner — moves out as an `@Observable` class. The model exposes it as `editor.runbook` and keeps thin delegating wrappers (`runMarkdownBlocksSequentially`, `markCodeBlockQueued`, `codeBlockState`) so existing view code compiles unchanged. The `RunbookCodeBlockKey` struct lifts to top-level so it stops being nested in `TextEditorModel`. (b) **`EditorAutoSaver`** — owns the two `DispatchWorkItem` pairs used for debounced save and auto-clear of the "Auto-saved" status message. The model now drives the autosaver via closures (`autoSaver.scheduleSave`, `cancelPendingSave`, `scheduleStatusClear`, `cancelStatusClear`) instead of holding the work-item state directly. The editor model's deinit collapses to just `stopWatchingCurrentFile()` — autosaver and runbook tracker own their own work-item cleanup. Both extractions get focused unit-test suites (`RunbookCodeBlockTrackerTests` 4 tests, `EditorAutoSaverTests` 5 tests) and the existing integration tests (`MarkdownRunbookRunAllTests`, `AttachedSessionNoteTests`, `CloseDirtyEditorPolicyTests`) continue to cover behavior through the model. No user-visible change.
- **`RepositoryPaneModel` Decomposition Step 1 (Phase 4a of A+ Refactor)**: Two responsibility clusters peeled off the repo model without touching the 1000-line view. (a) **`RepoCommitDraftStore`** — owns the per-directory commit-message draft persistence (load/save/clear keyed on `repoPaneDraft.<dir>`), the conventional-commit prefix list, the `applyPrefix(_:to:)` rule, and the `hasConventionalPrefix(_:)` detector. The model's `persistDraft` / `clearDraft` collapse to thin delegations, and the previously-inline UserDefaults calls move to one place. UserDefaults is injected so the store is fully unit-driveable against a scratch suite. (b) **`changeCount(touchedBy:)`** helper on the model collapses two of the three `staged + unstaged + untracked filter` repetitions into one parameterized method — `turnChangeCount` is now a one-liner over it. The remaining six `session*Files` / `other*Files` accessors stay intact for view binding compatibility; their dedup waits on the full `@Observable` split. New `RepoCommitDraftStoreTests` suite (10 tests) covers the store directly. The structural `@Observable` split (status / commit / history / branches / session each their own observable) is intentionally deferred — it has to land alongside the 1000-line view migration in a single focused pass, and bundling it with the rest of this sweep would jeopardize the green-build invariant maintained across every other phase. No user-visible change.
- **`RepositoryPaneModel` History Split (Phase 4b of A+ Refactor)**: The History section (commit log + stash list + search text + filtered-commits derivation) moves to a dedicated **`RepoHistoryState` `@Observable`** exposed as `repo.history`. SwiftUI tracks observation per accessed object, so a bump to `repo.history.historySearchText` no longer fans an invalidation out to the status / commit-composer / branches sections — those sections aren't accessing the history observable. The view's nine history-section access sites (commits count, search text field bound via `$repo.history.historySearchText`, filtered list iteration, stash list, stash empty-state) migrate alongside the model. `RepositoryPaneModelTests` test fixtures for history search/filter updated to write through `model.history`. The remaining four sub-states (status / commit / branches / session) stay on the outer model; their `@Observable` peel-off can land as follow-up commits using the same pattern with a known-safe migration path.
- **`PaneHeaderBar` Shared Component (Phase 5a of A+ Refactor)**: Four pane views (TextEditor / FilePreview / DiffViewer / Repository) each hand-rolled their own `HStack(icon, title, …, Spacer, …, Close)` header bar with the same paddings, font sizes, and styles. A shared **`PaneHeaderBar`** component now absorbs the common skeleton (`icon`, `title`, `onClose`, `closeHelp`) and exposes two `@ViewBuilder` slots — `titleAccessory` (between title and Spacer) and `trailing` (between Spacer and close button) — so each pane plugs its specific embellishments into the slots instead of repeating the surrounding layout. `FilePreviewPaneView` and `DiffViewerPaneView` migrate to it in this commit; `TextEditorPaneView` and `RepositoryPaneView` have more complex headers (autosave status, plan-progress, conflict banners, branch picker, ahead/behind, session summary, error chips) and stay on their hand-rolled bars for now — the shared component is shaped so those headers can migrate later by extending the slot count if needed. No user-visible change.
- **`PaneEnvironment` via SwiftUI Environment (Phase 5b of A+ Refactor)**: The five callbacks the side-panel tree's recursive view machinery used to thread through every `SplitNodeView` initializer (`onFocus`, `onUpdateRatio`, `onClosePane`, `onFilePathClicked`, `onRunCommand`) collapse into a single `PaneEnvironment` struct exposed via `@Environment(\.paneEnvironment)`. `SplitPaneView` sets the environment once at the root via `.environment(\.paneEnvironment, …)`, and `SplitNodeView` + `SplitContainerView` read it back via `@Environment` instead of taking the closures as init parameters. The recursion now passes three params (`focusedID`, `renderPhase`, `isInteractive`) instead of eight, and pane-level views (`TerminalPaneView`, `TextEditorPaneView`, etc.) receive their bindings as `{ env?.onFocus(id) }` closures captured at the leaf-dispatch site. 61 tests across the touched suites stay green; no user-visible change.
- **Liskov + Invariant Tests (Phase 6 of A+ Refactor)**: New `PaneNodeLiskovTests` suite (6 tests) treats every `PaneNode` conformer as substitutable behind the protocol existential and asserts the contract invariants on a single iterated fixture: each pane carries the id and kind it reports; `dispose()` is idempotent (callable twice on any conformer without crashing); `savedRepresentation()` emits the `SavedSplitNodeKind` mirroring the pane's `PaneType` and the same stable id; `hasUnsavedWork` is false by default and flips true *only* for a dirty `TextEditorPane`; and every conformer survives the round-trip `pane → any PaneNode → as? ConcretePane` that the visitor-based traversal and SwiftUI `leafView(for:)` dispatch ride on. Adding a new pane kind only requires extending the fixture array — every invariant in the file then applies to it automatically.
- **`PaneConformanceKit` + Parametrized Liskov Suite (Phase 12 of A+ Refactor)**: The single-fixture `PaneNodeLiskovTests` invariant loop factors into a reusable assertion bundle — **`PaneConformanceKit`** — exposing each invariant as a focused function (`assertIDAndKind`, `assertSavedRepresentationMatches`, `assertHasUnsavedWorkAgrees`, `assertSurvivesExistentialRoundTrip`, `assertDisposeIsIdempotent`) plus an `assertContract(_:editorWasDirtied:)` entry point that runs them all. The new **`PaneConformanceKitTests`** driver iterates a cross-product fixture (every pane kind × every reachable edit state — TextEditorPane shows up once clean and once dirty so the `hasUnsavedWork` policy gets exercised on both sides), runs the full kit on each combination, and also runs a second pass against the registry-reconstructed pane for each fixture so the persistence round-trip side of the contract gets the same coverage. Adding a new pane kind extends the catalog's `allCases(appModel:)` — every kit assertion auto-applies to it on the first compile. Any future module-extension pane can `@testable import Chau7` and call `PaneConformanceKit.assertContract(...)` directly, no test re-implementation required. Full package sweep stays green (2132 tests).
- **All Four Pane Headers Migrated To Shared `PaneHeaderBar` (Phase 11 of A+ Refactor)**: Phase 5a migrated the two simple headers (FilePreview, DiffViewer) and explicitly deferred the two complex ones (TextEditor, Repository). Phase 11 finishes the job. `PaneHeaderBar` is restructured to take a `@ViewBuilder title: () -> some View` slot instead of a `String`, so panes with interactive titles (TextEditor's tap-to-copy filename, Repository's branch-picker button + popover) can supply a custom view. A new `PaneHeaderTitle(_ title:)` convenience wraps a `Text` with the canonical 11pt-medium / line-limit-1 / middle-truncation styling so the simple panes don't lose ergonomics. Two existing call sites (FilePreview, DiffViewer) update from `title: preview.fileName` to `title: { PaneHeaderTitle(preview.fileName) }`. The two newly-migrated headers (TextEditor with its dirty dot / autosave status / conflict banner / plan progress + open/save/markdown-toggle/Run-All trailing buttons; Repository with branch-picker title + ahead/behind chip / session-mode chip / repo name accessory + session-toggle / refresh trailing buttons) collapse from ~100-line `HStack(...)` blocks to `PaneHeaderBar(icon:, onClose:, title:, titleAccessory:, trailing:)` calls. Every pane in the side-panel tree now goes through one shared component for its header chrome.
- **`RunbookHost` Protocol Collapses Markdown View's Five Closures (Phase 9 of A+ Refactor)**: `MarkdownRunbookView` previously took five separate closures (`onRunBlock`, `onRunAll`, `codeBlockState`, `onToggleCheckbox`, `onContentChange`) so every caller had to thread five bindings even when only one was relevant. They collapse into one focused **`RunbookHost`** protocol with five methods, plus a **`RunbookHostAdapter`** value type that bridges `TextEditorModel` + a "send command to terminal" closure into the unified surface. `TextEditorPaneView` now builds one adapter and hands it as `host:` — the view's closure count goes from 5 to 1. The `FileBuffer` protocol that was scoped alongside (a narrow file-buffer surface for non-markdown editor views) was reassessed and dropped: `TextEditorPaneView` consumes nearly the full editor surface today (dirty status, conflict banner, autosave status, plan progress, save/save-as), so the protocol would have ~15 members and the existing single view consumer would still bind all of them. Speculatively extracting it for a hypothetical future consumer would be over-engineering. A new `RunbookHostAdapterTests` suite (4 tests) pins the adapter forwards.
- **Decode-Side Pane Factory Registry (Phase 8 of A+ Refactor)**: `SplitNode.fromSavedNode`'s 6-case pane-kind switch (the last central kind dispatch left on the persistence side) collapses into a registry lookup. **`PaneFactoryRegistry.factories: [PaneType: (SavedSplitNode, PaneFactoryContext) -> any PaneNode]`** maps each pane kind to a factory closure pointing at the pane's new `static func makeFromSaved(_:context:)`. `PaneFactoryContext` bundles the inputs every factory needs (`appModel`, `paneStates`). Adding a new pane kind is now strictly additive across the encode (Phase 1c) and decode (Phase 8) sides — define the conformer, override `savedRepresentation()`, add `makeFromSaved`, and register a single dictionary entry. No central switch needs editing. The split-case stays inline (it's not a pane kind) plus a small `fallbackLeaf(...)` covers malformed snapshots so a corrupted disk file still restores to a sane tree shape. Each pane's `makeFromSaved` carries the per-kind seed logic that previously lived in the central switch — `TerminalPane.makeFromSaved` still seeds the AI provider / known repo identity / restore directory from `paneStates[id]`. A new `PaneFactoryRegistryTests` suite (3 tests) pins the registry contract: every `PaneType` has a factory, every factory produces a pane whose `kind` matches its registration key, and `SavedSplitNodeKind.paneType` maps leaf kinds correctly and returns nil for `.split`.
- **Complete Repo `@Observable` Split (Phase 7 of A+ Refactor)**: The remaining four `RepositoryPaneModel` sub-states peel into dedicated `@Observable` classes following the Phase 4b template, finishing what Phase 4b started on History. (a) **`RepoCommitDraft`** owns the in-flight commit `message` + `isAmend` flag (`repo.commit`); typing in the composer no longer invalidates other sections. (b) **`RepoStatusState`** owns the working-tree status (staged / unstaged / untracked / conflicted file lists + per-file diff stats) as `repo.status`; a `git status --porcelain` refresh stops re-rendering history / commit / branches. (c) **`RepoBranchState`** owns `currentBranch` + local + remote branch lists + per-branch metadata + ahead/behind counters as `repo.branchState`; a branch refresh stops cascading. (d) **`RepoSessionState`** owns the session-awareness layer (`sessionTouchedFiles`, `turnTouchedFiles`, action / timeline maps, `isSessionMode` / `forceGitMode`, `turnSummary`) as `repo.session`; an EventJournal-driven session refresh stops cascading. `func commit()` renames to `performCommit()` because Swift won't allow the verb method and the new `commit` noun property to coexist on the same type. The cross-section accessors (`sessionStagedFiles`, `otherStagedFiles`, `changeCount(touchedBy:)`) stay on the model since they correlate session state with status state. Each sub-state ships as its own commit (7a / 7b / 7c / 7d) — 5 source files, 4 sub-state classes added, ~70 view sites and ~10 test sites migrated total. 46 `RepositoryPaneModelTests` stay green throughout. With all four observables live, the per-section SwiftUI invalidation isolation is complete: any individual sub-state mutation re-renders only the view section that reads it.

### Security

- **Removed a published local-path artifact**: `docs/recovered-tab-session-backup-2026-04-15.json` — a tab/session recovery dump reconstructed from runtime logs — was committed and has been publicly reachable since 2026-04-15. It embedded the maintainer's real home directory, local repository paths, and tab/session identifiers in a project that advertises local-only privacy. The file is deleted, and `.gitignore` now covers `docs/*.backup.json`, `docs/*-backup-*.json`, and `docs/*-recovery-*.json` so the same class of recovery dump cannot be re-added by accident.
- **New commit guard against local-path leaks**: the `staged-secret-scan` preflight gate gained a `home-path-leak` rule that fails a commit when staged text contains a real absolute home path (`/Users/<account>/…` or `/home/<account>/…`) for an account name that is not a documented placeholder, a CI/toolchain prefix, or a test-fixture convention. It blocks the artifact class above at commit time instead of relying on review. Documentation placeholders (`/Users/yourname`, `/Users/<name>`, `/Users/$USER`), macOS shared locations, CI runner paths (`/home/runner`, `/home/linuxbrew`), and test fixtures (`/Users/me`, `/Users/dev`, `/Users/alice`) stay allowed, and that false-positive surface is pinned by tests.

## [0.3.1] - 2026-06-09

### Changed
- **Process-Tree Scan Goes Native (No Subprocess)**: The live AI-tool process-tree snapshot used to shell out to `ps` on a 1.5s timer — and a second `ps` scan added with argv-based detection had doubled the spawn rate, making the scanner the app's top CPU consumer in a live sample. The snapshot now enumerates the process table in-process via libproc (`proc_listallpids` + `proc_pidinfo`) and reads argv via `KERN_PROCARGS2` only for interpreter processes (`node`/`python`/`ruby`/`npx`), eliminating the recurring `ps` fork/exec entirely. A single `ps -axo pid,ppid,args` scan remains as a fallback if native enumeration ever fails, and a shared `buildSnapshot` keeps both paths producing identical results.
- **Terminal Poll Skips Trace Bookkeeping in Release**: `RustTerminalFFI.pollEvents` runs on the background-drain hot path (up to 60×/s per terminal) and unconditionally did per-poll counter/clock bookkeeping for trace logging even when trace was disabled. That work is now gated behind `Log.isTraceEnabled` (a cached `static let`), so a release build does no per-poll logging work.
- **Background Terminal Drain Backs Off When Idle**: The single 1 Hz timer that drains PTY output for background (deselected/hidden) tabs polled every registered view every second regardless of activity. Dormant views are now polled progressively less often (down to once per ~8 s) via a pure, tested backoff policy that resets to every-tick the instant output resumes, cutting steady background CPU. (The fully event-driven readiness-fd drain — idle tabs at zero CPU — needs Rust/FFI changes and is tracked as a follow-up; the active tab already uses the efficient blocking drain.)
- **Memory Pressure Now Reclaims Memory Instead of Only Logging**: OS memory-pressure signals were previously just logged — no cache shrank in response. A new `MemoryPressureCoordinator` fans the signal out to registered `MemoryReclaimable` caches: `.warning` sheds cheap, regenerable memory while `.critical` releases aggressively, and the bytes reclaimed are recorded on the memory-pressure breadcrumb so the response is observable. Per-tab terminal transcript rings (up to ~10 MB each, fully regenerable backfill data) are the first registrant — trimmed by half on warning, released entirely on critical. The dead, never-started `MemoryPressureMonitor` was removed.

### Fixed
- **Restore No Longer Drops Tabs After an Unclean Quit**: A regression from the file-bundle restore work made the UserDefaults restore copy write only at termination, so after a force-quit or crash the fallback could be a *stale* index that dropped recently-created tabs — even whole additional windows — when the file bundle didn't cover them (this is what lost a non-git tab and its Codex session on relaunch; it was never git-related). UserDefaults now stores a lightweight, **scrollback-stripped index written on every autosave**: tab/session IDs, directory, split layout, AI resume metadata, and panes are preserved (so a fallback restore reconstructs every tab with its `codex resume`), while only the heavy regenerable scrollback/preview payloads are dropped — those live in the bundle sidecars. This restores the pre-bundle freshness without re-introducing the multi-MB plist writes.
- **Memory Pressure Now Flushes Idle Tabs' Scrollback**: Non-selected tabs were always held in the `.warm` render phase and never reached `.hidden`, so `ScrollbackMemoryManager` never flushed their scrollback to disk — making non-selected tabs the bulk of a multi-GB footprint in many-tab sessions (the cause of multi-second input stalls observed at 1.2–2.0 GB with ~20 tabs open). Under sustained OS memory pressure, non-selected tabs are now demoted to `.hidden` (scrollback flushed to disk and the ring shrunk, reloaded on re-selection), via a new `isUnderMemoryPressure` lifecycle input plus a render-lifecycle re-evaluation on each pressure event. The selected tab is never demoted, the PTY keeps draining regardless of phase, and tabs return to `.warm` once pressure clears. This is what lets `MemoryPressureCoordinator` actually reclaim hundreds of MB instead of a few.
- **Live AI-Tool Tab Name Updates Faster Under Load**: The process-tree snapshot that resolves a tab's live AI tool (e.g. detecting a just-launched `claude` and renaming the tab) ran on a `.utility` QoS queue, so under heavy load (verbose logging, many active agents, continuous rendering) the poll and its result were deprioritized and the tab name could lag well past the 1.5 s poll interval. The snapshot queue is now `.userInitiated`; off-tick `refreshNow()` captures are coalesced so a burst of shell events across many tabs can't back up the serial queue; and command-start schedules a short settle-burst of captures (200 ms / 600 ms) so a just-`exec`'d child is detected within a few hundred ms instead of waiting for the next poll tick.
- **Clipboard History Poller No Longer Crashes on `NSPasteboard` Off-Main Access**: The clipboard-history poll timer ran on a background utility queue and read `NSPasteboard.general` (`changeCount` and `string(forType:)`) directly from that thread. `NSPasteboard` is not thread-safe; the off-main reads raced AppKit's pasteboard type cache and intermittently crashed in `objc_msgSend` (`EXC_BAD_ACCESS` / `SIGSEGV` in `-[NSPasteboard _updateTypeCacheIfNeeded]`). The poll now marshals to the main thread before touching the pasteboard; the `changeCount` guard keeps the main-thread cost negligible.
- **Tab Restore Stops Writing Multi-MB Blobs to UserDefaults on Autosave**: Session autosave (every 30s) re-serialized the entire preferences plist on the main thread by writing ~7 MB of tab/scrollback state into UserDefaults — the source of the recurring large-restore-payload breadcrumb (~176×/day). The file-based, integrity-checked restore bundle is now the primary store and is read first on launch for both the primary window and additional windows; UserDefaults is written only at termination as a one-version downgrade-safety mirror, with on-disk JSON backups kept as the final fallback. The bundle read is all-or-nothing (a corrupt sidecar falls through to the UserDefaults/backup chain), so restore safety is preserved.
- **Proxy High-Water Breadcrumb No Longer Floods**: The `proxy_request_high_water` incident breadcrumb fired on nearly every AI turn — request bodies grow a few KB per turn as conversation context accumulates, so a strictly-greater high-water gate tripped constantly (~90 `warning` entries/day). It now requires a material step over the prior mark and is recorded at `info` severity: it is diagnostic context correlated against memory-pressure incidents, not a warning condition.

## [0.3.0] - 2026-06-04

### Added
- **Terminal Runtime Facts**: The Rust terminal now exposes alternate-screen state through the Swift FFI and debug-state snapshot. Higher layers can distinguish full-screen TUI surfaces from normal shell scrollback without hardcoding provider names, and the alternate-screen regression test now asserts the state transition around `?1049h` / `?1049l`.
- **Generic TUI Scroll Policy**: Chau7Core now owns a pure `TerminalScrollPolicy` that chooses between normal scrollback, forwarding scroll to mouse-aware TUIs, and transcript history for alternate-screen surfaces with no terminal scrollback. Focused tests cover shell scrollback, mouse-reporting TUIs, alternate-screen transcript fallback, and visible transcript overlay scrolling.
- **Per-Tab Terminal Transcript Capture**: Terminal sessions now retain a bounded PTY transcript ring and mark command boundaries so output detected after an AI tool launches can be backfilled into the AI PTY log. The transcript ring is lock-protected, byte-bounded, and covered by tests for trimming, command-boundary backfill, and boundary behavior after trims.
- **TUI Transcript Scrollback Overlay**: Alternate-screen TUIs that do not expose normal terminal scrollback now get a generic transcript overlay when the user scrolls up, while mouse-reporting TUIs still receive scroll events directly. Terminal diagnostics and MCP `tab_output(source: "pty_log")` can now fall back to the in-memory transcript when no durable AI PTY log exists yet.
- **Registry-Driven Quality Firewall**: Git hooks now enter through thin Husky shims and delegate to `pnpm quality:*`, where a central Node runner executes gates declared in `scripts/quality/registry.mjs`. The new system adds staged-file secret/dependency/Python/JS guardrails, affected-surface pre-push scoping, conservative full-suite triggers, live dependency audits, registry-backed quality runner tests, content-hash caching, per-gate rerun commands, failure logs, dirty-worktree handling, release-only GitHub Actions policy validation, and focused runner/registry tests.
- **Grapheme-Cluster-Aware Terminal Model**: The Rust→Swift FFI snapshot now ships UTF-8 grapheme cluster bytes alongside the cell array, so ZWJ emoji (`👨🏽‍💻`), regional-indicator flags (`🇫🇷`), VS16 emoji presentation (`❤️ ✈️`), and NFD-decomposed sequences (`e + ́` → `é`) all survive end-to-end instead of being truncated to their first codepoint. Cell layout (`width`, `continuation`) is now explicit from Rust's `WIDE_CHAR` / `WIDE_CHAR_SPACER` flags — the Metal renderer no longer probes glyph advance to decide cell span, and wide glyphs tile correctly across two cells. NFC normalization runs in the snapshot loop via the `unicode-normalization` crate, so decomposed and precomposed forms share one atlas slot. The Metal glyph atlas is re-keyed by cluster bytes (`Data`) instead of codepoint; multi-codepoint clusters share a single atlas slot. The fragment shader gains a `colorGlyphFlag` (bit 12) branch that samples color-bitmap atlas slots (sbix / COLR / CBDT) directly as RGBA, with the per-glyph detection helper (`isColorGlyph`) left as a focused follow-up. Remote-snapshot wire format bumped CHG1 v1 → CHG2 v2 to carry the cluster buffer; iOS playback updated to match.
- **Split Restore Bundle Sidecar**: Tab autosave now dual-writes an integrity-checked restore bundle under Application Support. Critical tab, pane, split-layout, and AI resume identity fields stay in a compact manifest, while heavier scrollback, command blocks, and preview data move to SHA-256/byte-count-verified sidecar context files.
- **Full Disk Access Guardrails**: Chau7 now detects when it loses macOS Full Disk Access — which silently breaks every spawned CLI (codex, claude, shells) with "Operation not permitted" in protected folders like `~/Downloads` while the app itself looks fine — and surfaces a one-click-fixable alert deep-linking to the Full Disk Access settings pane, both proactively (a probe at launch and on app activation) and reactively (attributing a child-process `EPERM` in a protected folder to FDA via a two-factor classifier). A build-time `check-signing.sh` warns when a rebuild or re-sign would orphan the app's TCC grants, and Productivity → Permissions shows a Full Disk Access status row.

### Changed
- **Event Emitters Depend on a Publishing Boundary**: App-level and shell event emitters now depend on a narrow `AIEventPublishing` protocol instead of concrete `AppModel` state. Construction sites use the explicit `eventPublisher:` label, keeping detection/emission components focused on event production while `AppModel` remains the owner of routing, notification ingestion, observability, and recent-event storage.
- **Event Source Adapter Policy Centralized**: Generic AI, terminal-session, fallback-history, shell, app, API proxy, and unknown-source notification events now share one mapped-source adaptation path with source-specific policy isolated in a small registry strategy. Raw-type preservation, routing identity requirements, fallback reliability, and unsupported-event reasons stay covered by focused registry tests, reducing drift between event sources without changing the public `AIEvent` model.
- **CTO Read Optimization Pipeline Centralized**: File-backed reads and stdin-backed reads now share the same `chau7-optim read` filtering, truncation, non-empty-output preservation, and line-number formatting pipeline. This reduces drift between `cat`/file reads and stdin reads while keeping the previously added non-empty read guard in one tested place.
- **Restoration Autosave Reuses Idle Snapshots**: Autosave now routes pane scrollback persistence through the bounded tail export and keeps a versioned restoration cache while the terminal is idle. Real PTY output, injected buffer changes, and scrollback clears invalidate the cache, so restoration stays current without repeating idle full-buffer work.
- **Bounded Styled Scrollback Export**: The Rust terminal now exposes a bounded ANSI-styled tail export for restoration paths, so callers can request the recent terminal tail without constructing a multi-megabyte full-buffer string first.
- **Notification Banners Show Project Context**: Native and AppleScript fallback notifications now keep the title focused on the tool/state while adding a subtitle with repo, tab, or directory context when available, e.g. `Claude: Finished` with `Repo: Chau7 · Tab: Mockup`.
- **Deferred Restore Scheduling Is Selection-Aware**: Background identity hydration now backs off briefly after user tab switches and chooses the nearest pending tab to the selected tab instead of blindly draining FIFO. Restore telemetry records stage timings, payload bytes, and RSS deltas per tab so startup and fast-switch pressure can be diagnosed from logs.
- **AI Detection Simplified**: Removed the `.restored`-phase output-match lock, `shouldAllowRestoredProviderOverride`, and the `allowRestoredProviderOverride` parameter on `AIDetectionState.handleOutputMatch`. These existed to prevent output patterns from flipping persisted tab identity, but they also blocked legitimate provider switches when persistence drifted. Identity is now owned by the live process-tree signal; output patterns are gated by an explicit `authoritativeAppName` hint only. Public API of `AIDetectionState` is narrower — callers on the old parameter must drop it.

### Fixed
- **Telemetry Repair No Longer Exhausts Memory**: The deferred telemetry repair sweep read entire agent rollout JSONL files into memory (as `Data` *and* `String`); a single multi-GB Codex session drove the app to a 30+ GB footprint and triggered system out-of-memory kills (jetsam / WindowServer watchdog death). Transcript reads are now byte-bounded (oversized files parse only a trailing tail), the repair is idempotent — a new `transcript_repair_attempted_at` column stops it re-reading the same runs every sweep when metrics can't be derived — and JSON-parse churn is drained between runs.
- **Side-Panel Notes Autosave Immediately**: Opening a default text side panel now creates/loads the tab-scoped `.chau7/sessions/<tab-id>/note.md` immediately instead of leaving the editor untitled until the first manual save. Dirty note content is also flushed before the side panel is closed, so quick type-and-close workflows do not lose the note before the debounce fires.
- **CTO Read Optimization No Longer Returns Empty Output for Non-Empty Reads**: `chau7-optim read` now preserves the original command output whenever filtering would collapse a non-empty file, stdin payload, or selected range to whitespace-only output. This prevents comment-only/config-like files from making `cat`/read-style commands appear broken to Claude/Codex while preserving true empty-range behavior such as `sed` reads past EOF.
- **Detached HEAD No Longer Appears as a Branch Named `HEAD`**: Git branch reports now pass through one normalization policy before reaching repository models, identity cache, or passive tab chrome. Live git probes and shell OSC 9 reports suppress the detached-head sentinel and explicitly clear cached branch identity when the shell reports `HEAD`, preventing stale or misleading branch badges.
- **Branch Detection Survives Split OSC 9 Reads**: Chau7 now buffers OSC 9 terminal metadata across PTY chunks before dispatching branch, repo-root, exit, and foreign notification events, so startup repo metadata is not lost when escape sequences are split across reads.
- **Branch Detection No Longer Mutates Previous Repo Models**: Shell-reported repo-root changes now swap the terminal session onto the shared model for the reported root before applying branch updates, so moving from one repo to another cannot leak the new branch into the old repo's tabs.
- **Metal TUI Symbols Keep ANSI Color**: Metal color-glyph detection now honors emoji presentation before sampling embedded RGBA glyph data, so Codex/Claude text symbols like `✳` and `⏺` remain ANSI-tinted while real emoji such as `✅`, `🧪`, and achromatic FE0F symbols still render with embedded color. Grapheme atlas bearings are stored in baseline-local coordinates instead of leaking atlas packing positions.
- **Deferred Restore Now Hydrates Background Tabs Without Making Them Live**: The background restore scheduler no longer performs the full interactive tab restore for non-selected tabs. It now applies only factual AI identity metadata (provider/session ID) for routing and labels, leaves the saved state parked, and defers command-block restore, active AI state, startup bootstrap tracking, and resume-prefill delivery until the user selects the tab. Parked state is still used for export, close/reopen, and cross-window transfer, so autosave does not drop resume input or command history while avoiding live-render pressure from old restored tabs.
- **AI Session Routing Uses an Indexed Fact Table Before Recovery Scans**: Notification delivery, history adoption, and runtime strict-session lookup now route through a cached cross-window `TabRoutingIndex` keyed by explicit tab ID, AI session ID, provider/tool identity, and directory. The index is built from live terminal sessions plus deferred restore state, so background tabs with persisted Claude/Codex session IDs can be addressed before full restore runs. `TabResolver` remains as a recovery fallback, but normal authoritative events no longer start with repeated all-tab deep scans that produced ambiguous routing loops under many restored AI tabs.
- **ChatGPT Detection Stricter**: Tightened the output patterns for ChatGPT to require CLI-style indicators (e.g. `chatgpt cli`, `openai.com/v1`). This prevents false positives in projects named `Mockup` where proxy or analytics logs mentioning `openai.com` would incorrectly trigger a tab rename.
- **Attention Diagnostics Expose State/Style Split**: Tab summaries, state snapshots, and reconciliation logs now include a compact `attentionReport` with each tab's effective statuses, desired attention kind, state-owned marker, visible style summary, and selection state. Bug reports can now show cases like `status=waitingForInput` plus `style=none` directly instead of requiring separate log correlation.
- **Tab Highlights Now Reconcile From Live Session State**: Overlay tabs now run a state-only attention reconciler on terminal readiness changes, tab selection, initialization, and the tab-bar watchdog. If any pane in a tab is `waitingForInput` or `approvalRequired`, Chau7 applies a persistent orange attention style directly from session state without dispatching notification banners, sounds, or dock bounces. When the state resolves, only the style owned by this reconciler is cleared, so unrelated success/error/conflict notification styles are left alone.
- **State-Driven Tab Attention Policy Added**: Chau7 now has pure, tested rules for deriving tab attention from terminal session state (`waitingForInput` / `approvalRequired`) instead of treating notification delivery as the only source of truth. The policy defines precedence across split-pane sessions, repair behavior when a state-owned highlight disappears, and conservative clearing rules that avoid removing unrelated notification styles.
- **Terminal Wait-Pattern Detection Now Backstops Provider Notification Delays**: When an AI TUI output pattern transitions a terminal session from `running` / `stuck` into `waitingForInput` or `approvalRequired`, Chau7 now emits a provider-scoped heuristic attention event immediately instead of waiting solely for Claude/Codex hook delivery. This closes the gap where render telemetry already knew a tab was `waitingForInput`, but the tab was not highlighted until a later provider `waiting_input` event arrived. The heuristic event keeps existing resume-prefill and restored-session suppressions, carries the exact tab/session identity when available, and remains lower confidence than authoritative provider hooks so normal duplicate/fallback suppression still applies.
- **Waiting-Input Attention No Longer Gets Cleared by Follow-Up Events**: The notification pipeline used to clear persistent tab attention at event ingress for any authoritative non-permission event before duplicate/rate-limit/drop handling ran. A repeated `waiting_input` event could therefore clear the `bell.fill` highlight and then be dropped as a duplicate, leaving an agent waiting for input with no tab marker. Persistent attention is now cleared only by real resolution states; `permission`, `waiting_input`, `attention_required`, and Claude idle messages that explicitly say "waiting for input" keep the attention marker intact. Claude raw `idle` payloads with waiting-input wording are canonicalized as `waiting_input` instead of being routed through disabled idle actions.
- **iPhone Remote App Keeps Approval Sync Alive Across Relay URL and Background Edges**: The iOS remote app now derives its pending-approval polling URL from the relay base even when pairing stores a websocket `/connect` URL, ends the approval keepalive once no approval responses remain regardless of app foreground state, and hardens background-task expiration handling so an expired task cannot be ended twice or orphan the active task identifier. The project also drops the notification auth request back to alert/sound/badge and records explicit push-entitlement / iOS 18 deployment settings in the Xcode project.
- **Dangerous Output Highlighting Now Ignores Prose Mentions**: The dangerous-command highlighter used the same substring matcher for executable command lines and rendered output rows, so explanatory text like “do not run rm -rf” or “DROP TABLE appears in the migration notes” could be highlighted as if it were an actual command. Output scanning now strips prompt/markdown decorations, requires token boundaries plus an executable-style prefix, and keeps command-line matching permissive for real shell input. Focused tests cover wrapper commands, prompt-prefixed commands, and prose false positives.
- **Metal Now Forces Full Cell Refreshes in Scroll Storms and Visible Noninteractive Windows**: The corrupted shell line reports were consistent with stale Metal cell instances surviving throttled partial redraws: if a near-full-grid burst or background noninteractive refresh arrived with an incomplete dirty-row set, the renderer could legally reuse old cell instances for untouched rows and visually mix old glyphs with new command text. `RustMetalDisplayCoordinator` now upgrades those risky sync frames to full Metal instance refreshes whenever the tab is already in a scroll storm, is visible but noninteractive, or is already touching most rows. The normal interactive incremental path stays intact, and focused unit tests pin the full-refresh policy thresholds.
- **Shared Metal Coordinator No Longer Replays Stale Render Requests Across Tab Handoffs**: `RustMetalDisplayCoordinator` reuses a shared Metal render path across terminal views, but switching the coordinator to a different view left pending sync/present state in `TerminalRenderRequestCoalescer`. Under width changes or rapid tab switches, the new tab could briefly present work scheduled for the previous view before its own grid sync caught up, producing visibly wrong `Redb` frames. Cross-view handoff now resets pending render-request state and related retry/deferred-sync bookkeeping before the new view takes ownership, and a focused coalescer regression test pins the reset behavior.
- **Speculative Local Echo No Longer Survives Shell Redraws or View Demotion**: The duplicate-character reports were caused by Chau7 keeping speculative local-echo overlay cells alive after authoritative shell redraw output or after the view stopped being live/interactive. The real shell echo then appeared elsewhere while the optimistic copy remained on-screen. Local echo now immediately yields to redraw-style PTY output (`ESC`/cursor-motion or carriage-return rewrites) and is also cleared whenever a terminal leaves live presentation or interactivity, so predicted input cannot linger into passive snapshots or shell-owned repaints. Regression tests cover both redraw bypass and render-phase cleanup.
- **Deferred Codex/OpenAI Run Extraction No Longer Blocks Run Finalization**: `TelemetryRecorder.endRun` used to do provider transcript extraction synchronously before finalizing the run row. For Codex/OpenAI sessions that meant tab-close and run-end bookkeeping could sit behind history parsing and PTY fallback work on the hot path. Completed runs for those providers now finalize immediately with any already-known metrics, then perform transcript/tool-call extraction on a background utility queue and rewrite the completed run if richer content is found. Claude and deferred-shutdown paths stay synchronous, and a focused unit test now pins the provider/content-mode gating rule.
- **Metal Local Echo Presents and Clears Immediately**: The Metal bridge now consumes local-echo overlay cells, but local-echo overlay changes still only invalidated the CPU `RustGridView`. Active Metal tabs therefore waited for the next PTY/grid sync before predicted input appeared or cleared, defeating local echo's latency-hiding path and risking stale predicted characters after Enter/Ctrl+C. Metal-active overlay updates and clears now mark the grid dirty and call the display-sync callback immediately, while CPU rendering keeps its existing `needsDisplay` invalidation.
- **TerminalOutputCapture No Longer Aborts the App on Disk-Full / Closed-FD**: Thread `com.chau7.ptycapture` raised an uncaught `NSFileHandleOperationException` from `-[NSConcreteFileHandle writeData:]` at `TerminalOutputCapture.swift:71` and aborted the process (crash report 2026-05-10 09:45:15, disk at 97 % full, ENOSPC propagating into the write). `record(data:source:)` and `recordMarker(_:)` were calling the legacy `FileHandle.write(_: Data)` overload, which bridges to ObjC `writeData:` and **raises NSFileHandleOperationException** on `ENOSPC` / `EIO` / `EBADF` / `EPIPE`. Swift cannot catch ObjC exceptions, so the throw walked straight to `objc_exception_throw → __cxa_throw → abort()`. Both call sites now route through a private `appendOrDisable(_:)` helper that uses the throwing `write(contentsOf:)` API (already in use in the trim path on the same file), and on any error closes the handle, sets a session-scoped `isCaptureSuspended` flag, and short-circuits all further writes for the rest of the session. Reopening on every error would just reproduce the disk-full case forever; this is a debug-only capture path (`CHAU7_PTY_DUMP=1`), so failing closed beats crashing the app or spinning the same syscall.
- **OSC 7 Now Fires Before `CHAU7_STARTUP_CMD` Seizes the PTY**: Restored Claude / Codex tabs hit the resume-prefill OSC-7 watchdog (`Resume prefill: force-clearing isShellLoading after 8 retries`) on every launch, costing ~13 s on the prefill path before the watchdog finally cleared `isShellLoading`. The integration scripts (zsh, bash, fish) ran the user-supplied `CHAU7_STARTUP_CMD` *before* defining/running `smartoverlay_precmd` and registering `precmd` / `chpwd` / `--on-variable PWD` hooks. For AI-tab restoration the startup command IS the AI launcher, which seizes the PTY indefinitely — so the inline OSC 7 emission and hook registrations that come after it never executed at all, and alacritty's `onDirectoryChanged` callback (the path that calls `handlePromptDetected` and clears `isShellLoading` when shell integration is silent) never fired. The script blocks now define the integration and emit OSC 7 inline first, then run the startup command last; bash/fish gained an explicit inline `smartoverlay_precmd` call (zsh already had one). Side effect: also closes the "View 6 slow .zshrc / missing OSC 7" pattern seen in the same log sweep — slow rc files no longer delay the initial OSC 7 past the watchdog threshold.
- **RuntimeSession `.processCrashed` Now Valid From `.ready`**: When `RuntimeSession.handleApprovalTimeout` hit its 3rd consecutive timeout (`approvalTimeoutFailureThreshold`), it called `failTurn(reason: "approval_timeout")` first — which transitions `.awaitingApproval` → `.ready` via `.turnCompleted` — *then* attempted `transition(.processCrashed("approval_timeout_stuck"))`. The state-machine table didn't have a `(.ready, .processCrashed)` rule, so the failure transition was silently rejected and the session sat in `.ready` with `consecutiveApprovalTimeouts == 3`. Every subsequent approval re-tripped the same loop, logging `"approval timed out 3x but failed transition was rejected in state=ready"` indefinitely on `rs_7544542c` (sub-session). `.ready → .processCrashed → .failed` is now an accepted transition: a backend process can absolutely crash while idle, and the gap was the only non-terminal state missing from the crash path. Covered by a new state-machine unit test (`testReadyToFailed_processCrashed`); the existing `testRepeatedApprovalTimeoutsMarkSessionFailed` integration test now actually verifies what it claims.
- **Codex Quits Cleanly Instead of Riding the SIGKILL Path**: AI TUIs (Codex, Claude Code, …) implement a "Press Ctrl+C again to exit" confirmation, so the single SIGINT the termination ladder sent to the shell process group put Codex in its quit-prompt state but never exited it. The 2 s SIGTERM that followed bypassed Codex's own shutdown handler — it never tore down the WebSocket session or its `codex-darwin-arm64` PTY child cleanly — and the chain rode all the way to the 5 s SIGKILL stage on every Codex tab close (logs on 2026-05-08: `close_requested_ms ≈ 8500`, full SIGINT → SIGTERM → SIGKILL ladder, child `codex --model gpt-5.3-codex` left orphaned for the descendant kill). `forceTerminateShellProcessGroupIfNeeded` now schedules a second SIGINT 600 ms after the first one for AI sessions only — the standard double-Ctrl+C exit pattern — and surfaces a `second_sigint_ms` field in the `terminationDiagnosticsSummary` so future SIGKILL warnings show whether the second SIGINT actually fired. Plain shells are unchanged (they exit on the first SIGINT) and the SIGTERM/SIGKILL backstops are preserved.
- **Multi-Window Startup Live-Frame Race**: Per-window `OverlayTabsModel` registers its `terminalSessionVisibleFrameReady` observer in `init`, but the SwiftUI terminal view's first paint can fire the notification synchronously *before* the second window's init completes. The observer never sees it, the `StartupRestoreCoordinator` stops waiting, and the 5 s fallback synthesizes a live-frame call for every multi-window launch (`fallback_5s_no_live_frame` warning, both windows, exactly 5 s elapsed). The model now exposes `replaySelectedTabLiveFrameIfAlreadyPresented(reason:)`, called from `AppDelegate.showOverlayWindow` immediately after `noteWindowVisible` arms the fallback timer; if the selected session has a tracked visible-frame marker (`lastVisibleFramePresentedAt != nil`), it dispatches the live-frame note synchronously, and the fallback timer cancels itself. The timeout force-live path now preserves the next real visible-frame handoff instead of canceling it, so a late Metal frame can still reach startup restore naturally. Idempotent (the coordinator dedups), safe on single-window launches (the observer fires naturally there).
- **Tab cwd Tracks Claude Code Session Directory**: Tabs hosting Claude Code's TUI used to keep their `currentDirectory` stuck at the pre-TUI value when the user `cd`'d inside Claude. The host shell's `chpwd` hook can't fire for `cd`s typed into the alt-screen TUI — Claude takes over the PTY and the shell never sees a `cd` execute, so no `OSC 7` round-trip happens. Symptom on 2026-05-09: a tab's reported pwd matched the directory the shell launched in, not where the user moved Claude to. Claude's hook events already carry the session's authoritative cwd; `handleClaudeCodeMonitorEvent` and `handleClaudeCodeSessionIdle` now push it onto the bound tab's session via the new `TerminalControlService.updateSessionDirectoryAcrossWindows(tabID:directory:)` helper, so tab-pwd-derived UI (snippet context, repo grouping, telemetry tags) and the `currentDirectory` shown in tab metadata stay in sync as Claude moves between projects.
- **Wire Metal Coordinator on First switchToView After Init**: `RustMetalDisplayCoordinator.init(terminalView:gridProvider:)` pre-sets `self.terminalView = terminalView`, so the immediate `coordinator.switchToView(focusedRustView, ...)` call from the create branch in `OverlayTabsModel+Refresh.swift` had `newView === oldView`. The early guard treated that as a redundant call and returned without wiring `onDisplaySyncNeeded`, `isMetalRenderingActive`, or the container's `metalCoordinator`. The coordinator was created but never drew — the tab silently fell through to the CG fallback path inside `RustTerminalView`, which uses different geometry math and produced visible corruption ("text duplicated 4 lines above" on the front tab on 2026-05-09). The guard now only fast-paths when the view is *also* `isMetalRenderingActive`, and the disconnect block is gated on `oldView !== newView` so a same-view first-attach doesn't clobber its own active flag. Symptom in the live-views render summary: polls > 0, changed > 0, draws = 0, syncCalls = 0 across the entire session.
- **Granular Prompt Injection Triggers**: Per-repository prompt injection rules can now target every prompt, the first matching prompt in a shell session, or the first matching prompt after `/compact` or `/clear`. Trigger state is now consumed only when a matching repo rule actually injects, shell launches rotate their proxy correlation session id, and slash-command reinjection events are recorded before terminal input is forwarded so the next matching AI request sees the intended rule.
- **Disable Local-Echo Prediction for TUI Tabs**: Local-echo overlays predicted-input characters at the cursor position and suppresses the matching PTY echo when it arrives, hiding round-trip latency for plain shells. TUI apps (Claude Code, Codex, …) don't echo typed bytes back as plain ASCII — they redraw their own input box at a cursor-positioned location, which the prediction layer can't match. The overlay then stranded the typed characters at stale positions: user types `hello`, sees `hello` once from local echo, then Claude renders `hello` in its own input box, and on Enter the local-echo overlay still showed the original characters. The view now skips local-echo when `hostsAITUI` is set (the same live process-tree signal that already governs scrollback flush), eliminating "input appears twice" / "input remains after Enter" symptoms in AI tabs. Renamed `hostsAIToolForScrollback` → `hostsAITUI` to reflect its broadened role.
- **Stop Scroll-Storm Flapping Caused by the Throttle's Own Deferred Sync**: Entry into the storm required 3 consecutive high-dirty frames; exit required only 1 low-dirty frame. The throttle's coalesced deferred re-fire (66 ms) lands a sync with whatever's in the triple buffer — often unchanged, so dirty ≈ 0. That single low-dirty frame was enough to exit the storm, the next PTY burst re-entered it, and the cycle repeated. 819 enter/exit transitions logged in 2 h on 2026-05-05; effective frame rate stayed ~30 fps instead of the intended 15 fps and the app pressured to ~1.4 GB resident with 7+ s input lag spikes. Exit now requires the same 3-frame run as entry, making the hysteresis symmetric.
- **Codex MCP Config Now Self-Heals on Every Launch**: `upsertCodexMCPSection` previously inserted `command` and `args` only when the `[mcp_servers.chau7]` section was missing entirely; if the section existed but had stale fields (e.g. an `args = ["-c", ...]` from an early-development bridge that took flags, or hand-edits from a debugging session), the writer left those fields alone and Codex would launch the bridge with bogus arguments. The writer now always overwrites both `command` and `args` fields when the chau7 section exists, so any manual or out-of-date setting is corrected on the next Chau7 launch. Multi-line array literals for `args` are not yet recognised.
- **MCP Bridge Survives Chau7 Restarts**: `chau7-mcp-bridge` previously failed-fast if `~/.chau7/mcp.sock` wasn't already listening at startup, and exited the moment the socket dropped. Either condition caused the AI tool's MCP integration to mark chau7 dead until the user restarted the AI session — common when the user rebuilds and relaunches Chau7 with Claude Code or Codex already running. The bridge now (1) retries the initial connect for up to 30 s, so AI tools that race ahead of Chau7 at boot still attach, and (2) reconnects transparently on socket EOF / error, replaying the saved `initialize` request and any stdin queued during the gap so the AI tool sees an uninterrupted MCP channel across Chau7 restarts.
- **Wrapper Now Updates cwd on Chained `cd X && tui-app` Commands**: The bundled zsh and fish shell-integration wrappers registered `smartoverlay_precmd` only on prompt events (`precmd` / `fish_prompt`). Those fire *before* the next prompt is rendered, so a chained command like `cd ~/repo && codex` skipped the hook entirely — `cd` succeeded, the TUI seized the PTY, and the prompt-render that would have emitted OSC 7 never happened. The tab kept showing the pre-`cd` directory until the TUI exited. The wrapper now also registers on `chpwd` (zsh) / `--on-variable PWD` (fish), which fire immediately on directory change regardless of what command runs next.
- **Skip Scrollback Flush/Reload for TUI Tabs**: `ScrollbackMemoryManager`'s `flush()` captured the grid via `full_buffer_text` (row text only — no SGR colors, no cursor positioning, no preserved TUI state). On `reload()` after a hidden→warm transition, `replayBuffer` cleared the screen with `ESC[2J ESC[H` and replayed the flattened text. For shell tabs that's correct; for tabs running Claude Code, Codex, Aider, or any other long-running TUI, it destroyed the application's UI invariants — boxes/spinners/menus that the app had drawn went away, and subsequent in-place updates from the still-running TUI landed on a blank screen, producing visibly corrupted display. The view now flips `hostsAIToolForScrollback` based on the live process-tree signal (`liveAgentName`), and the manager skips flush/reload for those tabs while still resizing the ring (memory tracking unchanged for these phases).
- **Scroll-Storm Threshold Now Catches Near-Full Frames**: The previous classifier required `dirtyCells == frameCells` (every cell dirty) to enter the throttle, which exact-matches a synthetic case but misses the actual workload — AI TUIs leave a stable status/prompt row, so real streaming sits around 98–99 % dirty. A Claude session on 2026-05-04 was rendering 21294 / 21567 ≈ 98.7 % dirty for sustained windows and pressured the app to 1.2 GB resident before being force-quit. Threshold now triggers at ≥ 95 % dirty, which captures the real cases without false-firing on normal interactive use (where dirty is typically a handful of cells).
- **Cap Renderer Rate When Whole Viewport Is Dirty**: AI TUIs that stream log-style output (Codex, Claude Code, build watchers) dirty every row of the visible grid every frame, defeating dirty-tracking and uploading a full ~1.6 MiB instance buffer to the GPU per frame. At 30+ fps on a fullscreen viewport that's ~50 MB/s of GPU sync per visible tab — enough to saturate the Metal command queue and stall the main thread (multi-second input lag observed in 2026-04-30 freeze trace). The Metal coordinator now classifies a "scroll storm" after three consecutive full-grid redraws and throttles `setNeedsSync` to ~15 fps until the dirty rate drops below half the viewport, with a coalesced deferred fire so the final frame of a chunk still renders.
- **Drop Queued Metal Frames for Tabs Switched Away From**: A `metalView.needsDisplay = true` set just before the bound view's `notifyUpdateChanges` flipped to false (the synchronous side-effect of `applyRenderPhase(.warm)` during tab switching) would still trigger one `draw(in:)` at the next CADisplayLink tick, syncing the outgoing tab's grid to the GPU. During rapid tab switching with a chatty AI tab on the previous slot, those leaked frames added tens of MB of sync work per second to an already-saturated Metal command queue. The coordinator now bails early when the bound view is in drain-only mode.
- **Tab Restoration Backup Isolation**: Production tab-state backups keep the legacy recovery directory while dev and unidentified bundles write to bundle-scoped backup directories. Relaunch also retains the multi-window UserDefaults recovery payload until the next real save replaces it, so additional windows remain recoverable if startup exits early.
- **Render Lifecycle Focus Hardening**: Visible selected tabs now treat only the key window as input-priority outside startup restore, and selected-tab in-place refreshes reapply the full render phase before repainting. This closes a focus/drag path where main-but-not-key windows could keep full live Metal/event-drain rendering after another window took input.
- **Background Window Render Backpressure**: Selected tabs in visible background windows now stay in a passive-visible render phase and use the shared background drain instead of full event-driven live presentation. This prevents multiple non-key windows from multiplying full-grid Metal sync work while preserving the retained visible surface and restoring full live rendering when the window becomes input-priority.
- **Hidden Scrollback Reclamation Safety**: Hidden-tab scrollback reclamation now shrinks the Rust ring only after the scrollback cache is written, read back, and decoded successfully. Settings-driven scrollback changes also route through the render-phase manager, so hidden tabs stay at their memory floor instead of being expanded by a direct settings update.
- **Scrollback Retention Across Tab Phases**: Active, passive-visible, and warm tabs now keep the configured terminal scrollback capacity instead of shrinking to small render-tier caps during tab switches. Hidden tabs still flush scrollback to disk before reclaiming RAM, so memory savings no longer truncate visible tab history.
- **Tab Labels Reflect the Actually-Running Agent**: The tab's displayed AI tool (label, logo, color) is now derived live from the session's shell process tree instead of persisted metadata. A tab restored with stale provider metadata — for example, one saved as "Codex" where the user is now running Claude — self-heals within ~1.5s of the real tool appearing in the process tree. Persisted provider metadata still drives explicit resume prefills; it no longer drives display.

### Added
- **Repo-Scoped Split-Pane Session Notes**: An untitled side text pane in a repo-backed tab can now save directly to `.chau7/sessions/<tab-id>/note.md` inside the active repository. The same tab ID can keep separate notes per repo, and restore/reopen paths now auto-load the note for the tab's currently active repo when that file exists.
- **Fixed-Delay Startup Reveal**: Chau7 once again reveals restored windows after a short splash delay instead of blocking the whole app on full restore-drain completion, restoring the lighter startup contract from the stable release path.
- **Per-Repository Prompt Injection**: The proxy can now inject content into API requests on a per-repository basis. Configure rules in `~/.chau7/prompt-rules.json` matching by repository name (portable across machines) or absolute path. Each rule specifies a position: prepend to user message (default), append, or inject into system prompt. Works with Anthropic Messages, OpenAI Chat Completions, OpenAI Responses (Codex CLI), and Gemini. Rules auto-reload every 30 seconds without proxy restart.
- **Adaptive Render-Loop Throttling**: The active terminal now drops to a ~10 Hz polling cadence after a short stretch of no PTY activity, snapping back instantly on the first new byte, keystroke, mouse click, scroll, or IME commit. Idle tabs also skip redundant per-frame tint and cursor-blink work. Big reduction in wakeups/CPU for sessions that are mostly waiting on AI agents.
- **Active Tab Refresh Cap Setting**: New Settings → Terminal → Rendering picker (Display Native / 60 Hz / 30 Hz) caps how fast the focused tab drives its render loop. Default matches current behavior (display native up to 120 Hz on ProMotion). Lower caps trade a bit of scroll smoothness for battery life.
- **Lower Passive-Tab Polling Cadence**: Passive-visible tabs (split panes, unfocused windows) now poll at 15 Hz instead of 30 Hz — still smooth for glance-reading, half the wakeups.
- **Tier-Based Graphics Memory Release**: Background tabs (`.warm`/`.hidden` phases) now release NSImage snapshot caches and mark Metal textures/buffers volatile, cutting per-tab graphics footprint for unselected tabs and letting the OS reclaim GPU memory under pressure.
- **Spanish Language Support**: Full Spanish (es) locale with 2,612 translated keys and 41 .stringsdict plural entries. Informal "tú" form, standard Spanish computing vocabulary. Accessible from Settings > General > Language.
- **Verbose Pre-Commit Review Flow**: `scripts/pre-commit-review` now traces each tab/scripting step, retries transient socket reads, confirms prompt visibility before submit, and falls back to raw newline submission when needed.
- **Stored Review Event Query**: The scripting socket now exposes repo-scoped AI event queries with full messages and filtering, allowing review automation to consume Chau7’s stored finished result instead of scraping only terminal text.
- **Background Transcript Restore Fallback**: Background tabs can reuse cached remote transcript text when no live terminal view is attached, and interactive notification planning now covers elicitation and explicit tool/response failures consistently.
- **MCP `tab_wait_ready`**: New MCP wait helper blocks until a tab reaches deterministic exec-acceptance state (`can_accept_exec=true`) and returns the last observed tab status snapshot on timeout, so eval orchestrators can gate launch submission without maintaining their own polling heuristic.
- **MCP Observability Tools**: Added `chau7_runtime_info`, `chau7_runtime_events`, and `chau7_timer_inventory` so external observers can identify the exact Chau7 build/process, correlate app-owned lifecycle plus unified AI events, and inspect Chau7-owned timer/display-link state without scraping process heuristics alone.
- **MCP Snapshot + Subscription Feed**: Added `chau7_state_snapshot`, `chau7_subscribe`, and `chau7_unsubscribe` so external observers can switch from polling fan-out to one aggregated read plus a long-lived JSON-RPC delta stream with monotonic sequence replay.
- **Eval MCP Contract Hardening**: Snapshot and subscription payloads now expose explicit observer contract metadata, stable replay bounds, effective topic scopes, subscription health fields, and additive heartbeat notifications so eval clients can treat Chau7 MCP as a deterministic observer surface instead of relying on implicit timing heuristics.

### Fixed
- **Visible Tab Stability Reset**: Selected tabs now use a single live presentation path again. Snapshot/cursor handoff overlays no longer stack on top of the live terminal, non-selected tabs no longer stay attached just because they are MCP-controlled, and deferred background restores no longer start mutating tabs immediately after reveal.
- **MCP Tab Readiness Contract**: `tab_status` and `tab_create` now expose deterministic exec-acceptance fields (`can_accept_exec`, `exec_acceptance_mode`) alongside stricter prompt-ready fields (`ready_for_exec`, `readiness_reason`, `has_terminal_view`), and `tab_exec` is documented as bootstrap-queueable so launchers can start commands immediately instead of serially waiting on shell-loading heuristics.
- **Retained-Frame Tab Reveal Timing**: Snapshot-backed tab switches now keep the retained frame visible until the selected terminal reports its first live sync, eliminating the brief grey flash caused by the previous fixed 16ms handoff guess.
- **Cold Tab Snapshot Synthesis**: When a target tab still has a retained Rust terminal view but no cached frame yet, Chau7 now captures a retained snapshot before the switch and reuses the same live-frame-ready callback for reused terminal views, closing the remaining grey-flash path for cold tabs.
- **Cold Tab Switch Handoff**: Inactive tabs now fall back to a retained last-rendered frame during selection handoff, and restore-bootstrap phase changes immediately re-evaluate suspension so restored tabs cool down promptly instead of staying live longer than intended.
- **Codex Rollout Quota Parsing**: Telemetry now parses pretty-printed Codex rollout JSON objects in addition to one-line JSONL, so quota snapshots and rate-limit windows are recovered reliably from multiline history files.
- **Legacy Scripting Session API Removed**: The local scripting socket no longer exposes `create_session`, `get_session_events`, `submit_session_turn`, `get_session_result`, or `stop_session`. Review automation now relies on the existing tab-first scripting methods plus repo events/output instead of the runtime-backed session wrapper layer.
- **MCP Runtime Surface Removed**: `runtime_*` tools are no longer callable through MCP. Public MCP clients now get a strictly tab-first live-control surface plus telemetry/history tools, while runtime orchestration remains internal to the app.
- **MCP Live vs Telemetry Session Contract**: `tab_list` and `tab_status` are now documented as Chau7's primary live discovery/control path for active AI work, while `session_list` and `session_current` are explicitly framed as telemetry/history views instead of the live source of truth.
- **MCP Lifecycle and Tool Error Semantics**: The embedded MCP server now enforces initialize/initialized ordering, negotiates supported protocol versions, returns JSON-RPC protocol errors for unknown tools and malformed tool calls, and marks execution failures with `result.isError` plus structured content instead of reporting every tool failure as plain success text.
- **MCP Tool Abuse Guardrails**: Chau7 now ships a dedicated per-tool MCP rate limiter with more generous budgets for high-frequency polling tools, reducing same-user client hammering without breaking normal runtime/status polling.
- **SwiftPM Docs Scan Cleanup**: Local package builds now exclude `Sources/Chau7/Performance/SIMDTerminalParser.swift` from the docs/resource scan so the performance source file is not misclassified as bundled documentation.
- **PTY Log Output Normalization**: `tab_output(source: "pty_log")` now flushes the active AI PTY log first and normalizes ANSI redraws plus backspaces before parsing, improving live Codex/Claude transcript extraction from interactive sessions.
- **Visible MCP Runtime Launch Failures**: `runtime_session_create` now fails explicitly when Chau7 cannot create a user-visible tab, returning structured `visible_tab_creation_failed` metadata instead of silently validating a hidden PTY-only launch path. MCP client connections also stay open longer during slower eval/debug workflows to reduce idle `Transport closed` disconnects.
- **MCP Tab Window Routing**: `tab_create` now defaults to the active overlay window instead of always targeting the first registered window, so MCP-created tabs appear in the window the user is currently looking at.
- **Tab Restore and Creation Regressions**: Rolled back the render-tier startup path and direct scrollback injection restore path after they caused slow `Cmd+T` tab creation and corrupted fresh post-restore AI history layout. Restore keeps artifact filtering but now replays scrollback through the shell again for stable geometry.
- **Tab Highlight Coverage**: `waiting_input`, `tool_failed`, `response_failed`, and `elicitation` events now highlight tabs. Added trigger catalog entries for the 3 new event types. Enabled `idle` trigger by default. Elicitation participates in repeat dedup.
- **Power Efficiency**: Adaptive clipboard polling (1s foreground, 5s background), shared background drain timer (1 timer for N tabs instead of N timers), event-driven focus/DND detection (zero polling), timer leeway on all fixed timers, and wakeup stats logging every 5 minutes.
- **Dev Server Detection Reliability**: Fixed 6 issues — server restarts now re-detected (removed early bail), extended burst timing to 25s for slow Docker starts, commandDidFinish discovers new servers, added 30s liveness polling, and dynamic netstat PID column parsing.
- **Pre-Commit Review Hook Context Flow**: `scripts/pre-commit-review` now drives the real tab/app lifecycle through the scripting socket — create tab, wait for shell, launch Codex, wait for interactive readiness, send the staged-diff prompt, submit it, poll PTY output for the final JSON block, and close the tab. The hook no longer depends on the brittle delegated-session shortcut path for staged reviews.
- **Deterministic Pre-Commit Review Completion**: `scripts/pre-commit-review` now polls stored repo events for the authoritative final review payload before falling back to terminal transcript scraping, eliminating the mismatch where Chau7 had already recorded the result but `get_output` still returned incomplete redraw text.
- **Pane-Owned AI Resume Restore**: Split tabs now restore AI resume commands per saved terminal pane instead of routing a single resume prefill through whichever pane ends up focused after rebuild, preventing one pane from inheriting another pane’s restore command.
- **Restore Ownership Validation**: Resume prefills now verify the target pane’s directory and restored AI identity before insertion, and skip stale or drifted pane matches instead of guessing and injecting the wrong resume command.
- **Restore Delivery Ledger**: Resume restore now records per-pane scheduled, queued, delivered, rejected, and superseded outcomes so stale retries and ownership failures are explicit in logs and tests instead of silent.
- **Restore Supersession Guard**: Late stale retry callbacks no longer overwrite a newer pane’s delivered restore outcome with a superseded marker, so the restore ledger preserves the final winning pane state.
- **Shortcut Helper Positioning**: Moved helper hint box closer to tab bar — 4pt gap from both tab bar bottom and window right edge for consistent spacing.
- **Pricing Table Accuracy**: Fixed wrong prices for Claude Opus 4.6 ($15→$5/$75→$25), Haiku 4.5 ($0.80→$1/$4→$5), and Gemini 2.0 Flash (free→$0.10/$0.40 paid tier). Added ~20 missing models (GPT-5.x, GPT-4.1, o3/o4-mini, Gemini 2.5). Unknown models now log a warning with the model name instead of failing silently. Gemini fallback uses Flash pricing instead of free tier.
- **Dashboard Polling Waste**: Dashboard now polls adaptively — 2s when agents are active, 5s when idle, 10s with no agents — instead of a fixed 2s interval that wasted CPU even with zero agents running.
- **Cost Lock Safety**: Replaced bare `costLock.lock()/unlock()` pairs with `defer` pattern to prevent lock leaks on unexpected errors.
- **Commit Success Stale**: The "Committed successfully" banner now auto-dismisses after 3 seconds instead of persisting indefinitely.
- **IPC Data Loss**: Proxy IPC socket now retries once on a broken connection before giving up, preventing silent data loss after app restarts.
- **Event Buffer Performance**: Replaced O(n) `insert(at: 0)` in ProxyIPCServer's event buffer with O(1) append + reverse-on-read.
- **DB Query Performance**: Added compound index `(timestamp, cost_usd)` for `dailyTrend()` queries. Added `ANALYZE` after migrations to update SQLite's query planner. Added automatic pruning of API call records older than 180 days.
- **Proxy Health Monitoring**: Dashboard now calls the proxy's existing (but unused) `/health` endpoint every 5th poll cycle and shows a warning triangle in the header when unhealthy.
- **Dashboard Sheet Sizing**: Start Agent and Review Commits sheets now use adaptive widths (min/ideal/max) instead of hardcoded pixel values that broke on small displays.
- **Timeline Pagination**: Dashboard timeline now shows a "Show more..." button when more than 50 events exist, instead of silently truncating.
- **Bug Report Success Feedback**: The in-app issue reporter now formats the relay-returned issue number correctly in its success banner and falls back to a generic success message if no number is returned.
- **Inherited Repo Group Stickiness**: Tabs created from a grouped tab now drop inherited repo-group membership once they move to a different repository, instead of staying stuck to the original group.
- **Directory-Based Inherited Repo Groups**: `newTab(at:)` now installs the same repo-group observer as standard new tabs, so grouped tabs opened directly into another directory also detach correctly when they resolve to a different repository.
- **Dashboard Accessibility**: Agent cards now have combined accessibility labels (backend, state, tokens). Batch action buttons have accessibility hints. Health indicator uses localized strings.
- **Custom Pricing Documentation**: `~/.chau7/pricing.json` format is now documented with a JSON example in code comments. Malformed files now log a warning instead of being silently ignored.
- **Telemetry Active-Run Queries**: `run_list` and `run_get` no longer duplicate active runs that were already inserted into SQLite at `runStarted`. MCP telemetry responses now consistently annotate `run_state` (`active` or `completed`) and `content_state` (`missing`, `partial`, `final`) so orchestrators can distinguish live partial data from finalized runs.
- **Active Codex Transcript Visibility**: `run_transcript` now surfaces live Codex prompts from `~/.codex/history.jsonl` before `runEnded`, with PTY-log fallback for active sessions that do not yet have persisted turns. Active Codex runs no longer appear as empty shells while the session is still in progress.
- **Session Rollup Clarity**: `session_list` now includes `active_run_count`, `completed_run_count`, `latest_run_id`, and `latest_run_state`, making resumed session IDs with multiple historical runs easier to interpret.
- **Forced Shell Termination Diagnostics**: SIGTERM/SIGKILL escalation logs now capture close-to-signal timing, PTY log state, and a process-tree snapshot with command lines so stuck shell shutdowns are actionable instead of opaque.
- **Full Token Tracking**: Proxy now extracts cache creation, cache read, and reasoning tokens from Anthropic, OpenAI, and Gemini API responses (both streaming and non-streaming). Previously hardcoded to 0, causing dashboard to drastically underreport usage with prompt caching.
- **Accurate Cost Calculation**: Cost now accounts for provider-specific cache pricing — Anthropic cache reads at 0.1x input rate, cache writes at 1.25x; OpenAI cached tokens at 0.5x. Previously all tokens were billed at full input rate.
- **Token Estimation Fallback**: When metadata extraction fails on a 200 response, proxy estimates tokens from request/response body sizes (~4 chars/token) instead of silently recording 0.
- **Dashboard Token Display**: Agent cards now show total tokens including cache, with hover tooltip showing per-type breakdown (input/output/cache write/cache read). Per-agent and total cost shown in header.
- **IPC Cache Token Propagation**: `ProxyIPCServerData` and `APICallEvent` now carry `cacheCreationInputTokens`, `cacheReadInputTokens`, and `reasoningOutputTokens` through the full pipeline (proxy → IPC socket → Swift app → dashboard).
- **Recent Proxy Call Context**: Debug Console analytics now shows each recent proxy call with local hour, repo name, and endpoint context so API activity can be tied back to a project quickly.

### Added
- **Metal Rendering Parity Audit and Fixes**: Added an explicit `MetalRenderParityAudit` manifest for wide glyphs, emoji fallback fonts, ligatures, OSC8 link underlines, selection, local echo overlays, inline images, and command-block tinting. Metal now applies local-echo overlay cells before GPU conversion and draws OSC8 link underlines for link cells that do not already carry an explicit SGR underline. Regression tests cover the bridge behavior and audit coverage/statuses.
- **Render Surface Diagnostics v2**: Bug reports now include a richer render-surface snapshot with window content size, terminal bounds, surface frame, grid origin, raw/effective/max rows and columns, cell size, point and pixel remainders, Metal view bounds, drawable size, last presented frame age, render coalescing counters, and typed retry state. The formatter is covered by regression tests so future geometry investigations get stable field names.
- **Metal Retry Policy for Transient Render Failures**: Metal draw retries now flow through a typed `TerminalRenderRetryPolicy` with concrete reasons for font setup, missing grid snapshots, zero-size views, missing drawables, zero-cell layouts, and commit failures. Retries stay responsive for short fullscreen/drawable transitions, back off under repeated failures, and reset after a committed frame; new unit tests cover delay, log sampling, reason changes, and recovery reset.
- **Metal Render Coalescing Diagnostics**: `TerminalRenderRequestCoalescer` now tracks pending sync/present work, total requested work, and coalesced request counts so heavy AI-output bursts can be audited as latest-frame-wins instead of one GPU upload per obsolete intermediate state. Regression tests cover sync bursts, present-only bursts, and newer requests arriving while an older draw commits.
- **CPU/Metal Render Layout Parity Harness**: `TerminalRenderGeometry` now exposes the grid origin, whole-cell rectangles, and scale-adjusted remainder pixels from the single pure geometry contract used by both render paths. New parity tests assert that CPU and Metal layout decisions agree for rows/columns, mouse-cell mapping, cursor rectangles, and fractional remainder handling before visual QA.
- **Telemetry Query Projection Helpers**: Added shared projection helpers for live-history Codex parsing, active/stored run deduplication, and telemetry content-state evaluation, with regression coverage for duplicate active runs and active transcript parsing.
- **Scripting Review Automation API**: The local scripting socket now exposes `start_review`, `wait_review`, and `get_review_result` so external tools can launch delegated code reviews, wait on completion, and fetch structured findings without speaking MCP directly.
- **Pre-Commit Delegated Code Review**: Added `scripts/pre-commit-review` plus a registered staged quality gate that reviews staged diffs through Chau7 when the scripting socket is available, prints structured findings in hook-friendly output, and can skip open when Chau7 is unavailable.
- **Repo-Level Pre-Commit Review Policy**: Repositories can now ship `.chau7/pre-commit-review.conf` to set the delegated review gate mode (`off`, `advisory`, `high`, `any`), timeout, backend, and optional model override, with environment-variable overrides for CI and local workflows.
- **Default Pre-Commit Reviewer Model**: Delegated staged-diff reviews now default to `gpt-5.3-codex` on the `codex` backend unless the repo config, environment, or CLI flags override the model selection.
- **Structured Delegated Results**: Runtime sessions can now carry JSON-schema-like result contracts, extract structured results from completed turns, and expose them via MCP `runtime_turn_result` with transcript-derived fallback when needed.
- **Delegated Session Policies**: Runtime sessions now support policy objects for max turns, max duration, child delegation, depth limits, and tool allow/block rules. Runtime-owned limits are enforced directly and policy metadata is propagated into child session environments.
- **Delegated Session Lifecycle Tools**: MCP now includes `runtime_session_children`, `runtime_session_cancel_children`, `runtime_session_retry`, and `runtime_turn_wait` so orchestrators can manage delegated task trees without polling raw event streams alone.
- **Dashboard Review Workflow**: The multi-agent dashboard now surfaces delegated lineage and structured-result summaries, and adds a built-in Codex commit-review launcher with a default review schema and review-safe policy defaults.
- **Delegated Runtime Session Metadata**: MCP-created runtime sessions now accept generic delegation fields (`purpose`, `parent_session_id`, `parent_run_id`, `task_metadata`, `delegation_depth`) so parent agents can launch child tasks with explicit lineage instead of repo-wide heuristics.
- **Delegated Telemetry Lineage**: Runtime-managed AI runs now persist delegation lineage and task metadata into telemetry, and MCP `run_list` can filter by `parent_run_id` to fetch exact child runs for a parent task.
- **Staged-Diff Review Templates**: The built-in code review task template now supports staged-diff prompts with explicit staged file lists and patch payloads, so orchestrators can review what is about to be committed instead of only previously created commits.
- **Locale Coverage Completion for New L() Keys**: English, French, Arabic, and Hebrew bundles now include the remaining shipped UI strings added during the recent localization sweep, including settings search/help copy, dashboard copy, alert text, snippets examples, and long-form in-app help topics. Localization parity and translation completeness are back to green with format-specifier safety checks passing.
- **Locale Identity Cleanup Pass**: Final locale polish translated the remaining user-facing labels, alerts, and help titles that were still left in English after the bulk sweep. The remaining identical strings are now limited to intentional identities such as product names, browser names, file paths, protocol literals, and placeholder-only formats.
- **Remote Docs Colocation**: Moved the remote protocol spec next to `services/chau7-remote` and split iOS-specific remote UX and Live Activity notes into `apps/chau7-ios/docs`, removing the old orphaned top-level `docs/remote-control` folder.
- **Doc Ownership Cleanup**: Added a canonical documentation map, collapsed the stale macOS-specific contributing guide into a pointer doc, and removed planning and assessment docs from the public repository so public docs and working notes stop competing.
- **Repository Pane**: Full git UI as a split pane (⌘⌥B). Stage/unstage files, commit (⌘Enter), switch/create/delete branches, push/pull, stash save/pop/drop, commit history with search, merge conflict resolution (accept ours/theirs). Ahead/behind indicator, branch/stash hover tooltips, conventional commit prefix chips, commit message persistence. Session-aware mode: when an AI agent is active, shows only agent-touched files with diff stats, turn summary (tools, tokens, duration), "Ask Agent" commit message button, and resets after push. All operations run via background `Process` with inline error display. Persists across tab restore.
- **Technology, Licenses & Acknowledgments Help Page**: New help topic documenting the monorepo layout, languages, Rust crates, bundled binaries, third-party dependencies (swift-atomics, RTK fork), system frameworks, and notice file locations. Accessible from Help menu and About settings.
- **Third-Party Notices**: Added `THIRD_PARTY_NOTICES.md` and `LICENSE-RTK-APACHE` for RTK dual-license tracking (MIT + Apache-2.0 upstream ambiguity).
- **Privacy-First Bug Report Dialog**: New in-app issue reporter (⌥⌘I) with all sensitive sections off by default, per-toggle tab pickers, live markdown preview, inline privacy warnings, and optional remembered contact info. Submits privately via Cloudflare Worker relay.
- **Issue Reporting Privacy Page**: In-app GDPR-compliant privacy disclosure accessible from the bug report dialog. Lists sub-processors (Cloudflare, GitHub) with data categories, retention, legal basis (Art. 6(1)(f)), international transfer coverage, DPA links, and data subject rights.
- **Relay /issue Endpoint**: Cloudflare Worker `POST /issue` proxies to GitHub Issues API with server-side PAT, Durable Object rate limiting (5/hour/IP), repo path sanitization, and CORS support.
- **Repo-Level Aggregated Metrics**: Per-repository stats (command count, success rate, AI runs, tokens, cost, providers, top tools) computed on demand from both SQLite stores. Surfaced in Debug Console "Repos" analytics tab, Data Explorer enriched rows, and TabHoverCard condensed line (togglable via `hoverCardShowRepoStats`).
- **Click-to-Copy Document Name**: Clicking the file name in the text editor pane header copies it to the clipboard.
- **Notification Delivery Ledger**: Every AI notification event now records an explicit delivery lifecycle (ingested, coalesced, retry scheduled, prepared, dropped, rate-limited, actions executed, completed) with resolved tab, drop reason, and banner/style outcomes.
- **Notification Reliability Dashboard**: Debug surfaces now summarize recent notification completions, drops, retries, rate limits, and authoritative deliveries for faster triage.
- **Repository Tab Grouping**: Tabs can be grouped by git repository (Off/Auto/Manual modes). Grouped tabs show an inline repo-name tag chip with a thin connecting line overlaying their top borders, and suppress the redundant repo path from individual tab titles. Auto mode groups by detected gitRootPath; Manual mode lets users right-click to add/remove tabs from groups. Free drag reorder preserved.
- **Split Pane File Preview**: Read-only file viewer with syntax highlighting for text and native rendering for images (png/jpg/gif/svg/webp). Opens via Cmd+Opt+P or Changed Files context menu.
- **Split Pane Diff Viewer**: Unified git diff view with colored additions/deletions, dual line numbers, and Working/Staged mode toggle. Opens via Cmd+Opt+Shift+D or Changed Files "Open Diff" context menu.
- **Remote iPhone Efficiency Pass**: Chau7 Remote now processes incoming frames off the main actor, adds `os_signpost` instrumentation for remote frame processing and ANSI stripping, requests a fresh active-tab snapshot on foreground resume, and preserves approvals/prompts when the background keepalive expires.
- **Selected-Tab Remote Streaming**: The macOS remote sender now streams terminal output and snapshots only for the tab currently selected on iPhone, reducing background traffic and receive-side render work.
- **Remote Background Approval Mode**: The Chau7 Remote iPhone app now keeps a short-lived background session alive in approvals-only mode so pending approvals and detected interactive prompts can still sync after the app backgrounds.
- **Remote Push Approval Delivery**: The Cloudflare relay and Go remote helper now support APNs-backed push registration and push-triggered approval delivery for the Chau7 Remote iPhone app when the phone is no longer actively connected.
- **Experimental iPhone Terminal Renderer**: Chau7 Remote can now render a real Rust-backed terminal grid on iPhone behind a toggle, while keeping the text renderer as a fallback.
- **Interactive Remote Prompts**: iPhone remote clients now surface detected Claude and Codex terminal prompts in the Approvals tab and can reply with a mapped option directly to the originating tab. Destructive options require a second confirmation on iPhone.
- **MCP `tab_output` source=pty_log**: New `source` param on `tab_output` reads the ANSI-stripped PTY output log instead of the terminal buffer. Captures full AI session output including alternate-screen content that TUI-based tools discard on exit. Works for all AI providers.
- **MCP `wait_for_stable_ms`**: New param on `tab_output` polls the terminal buffer until content settles, fixing the race where `is_at_prompt` fires before the agent's final response finishes rendering
- **PTY Log Fallback Transcript**: `run_transcript` now falls back to the ANSI-stripped PTY output log when provider-specific extraction fails, capturing full agent output including alternate-screen content from TUI-based tools
- **Terminal Buffer Fallback Transcript**: Secondary fallback captures the terminal scrollback at run-end time for non-TUI agents
- **Menu Bar Only Mode**: New setting hides Chau7 from Dock and Cmd+Tab (activation policy `.accessory`)
- **Floating Window Mode**: New setting keeps the terminal window above other apps (`.floating` window level)
- **Angle Bracket Matching**: Editor now matches `<>` pairs and supports jump-to-matching-bracket
- **Whole-Word Terminal Search**: New toggle wraps search query in `\b` word boundaries
- **Relative/Hybrid Line Numbers**: Editor gutter supports absolute, relative, and hybrid line number modes with dynamic width
- **Cursor Blink Rate**: Configurable blink interval (0.3–2.0s) and custom cursor color (hex)
- **Visual Bell + Rate Limiting**: Bell can flash the screen (combinable with audible), with configurable minimum interval
- **Keybindings JSON Export/Import**: Standalone export/import methods for keybindings separate from full settings
- **Custom API Pricing**: `~/.chau7/pricing.json` overrides the built-in model pricing table
- **TTFT Latency Tracking**: Time-to-first-token measured via firstByteReader wrapper. Stored in SQLite, logged, and sent via IPC.
- **Font Ligature Rendering**: Metal renderer now shapes multi-character sequences via CoreText. Fonts with OpenType ligature tables (Fira Code, JetBrains Mono, Cascadia Code) automatically display ligatures. Configurable via `enableLigatures` setting.
- **OSC 133 Shell Integration**: FinalTerm/iTerm2 shell integration markers parsed in Rust interceptor. Provides authoritative prompt/command/output region tracking with exit codes. Feeds ShellEventDetector for accurate command lifecycle. When present, heuristic detection (echo-based start, timeout-based finish, OSC 7 prompt inference) is suppressed.
- **TelemetryStore Resilience**: SQLite insert failures now log the actual error message (was logging only the record ID). Database integrity check on startup with automatic recreation on corruption.
- **TabResolver Accuracy**: Directory disambiguation now prefers the most recently active tab instead of the first match. Fallback uses most recently active tab instead of most recently created. Eliminates most ambiguous matches.
- **Watchdog Tolerance**: Tab bar health check now allows ±2 tolerance in rendered count to prevent false recovery triggers during transitions.
- **Log Noise Reduction**: Toolbar lifecycle events (appeared/disappeared/visibility) downgraded from WARN/INFO to TRACE.
- **Show Changed Files**: Git diff snapshot at command start (OSC 133 C) and finish (OSC 133 D) identifies files modified by each command. View > Show Changed Files (Cmd+Option+G) or via keybinding.
- **File Drag & Drop**: Drop files onto terminal to paste shell-escaped paths. Option+drop images for base64 data URI (for AI CLIs). 10MB size cap.
- **chau7:// URL Handler**: `chau7://ssh/user@host`, `chau7://run/<base64>`, `chau7://cd/path`, `chau7://open/path` open tabs or files from external apps. Run commands require user confirmation.
- **Markdown Runbooks**: Open a .md file in the editor pane → auto-renders with executable code blocks. Click "Run" on each block or "Run All" to execute in the adjacent terminal.
- **Idle Tabs Dropdown**: Tabs idle 10+ minutes are collected into a dropdown chip at the start of the tab bar. Hover shows tab hover card. Click to select, "Close All Idle" to clean up. Configurable in Settings > Tabs.
- **Keyboard Shortcut Standardization**: All Chau7-specific shortcuts now use Cmd+Option. Standard macOS shortcuts unchanged. Tab selection (Cmd+1-9) internationalized for all keyboard layouts.
- **API Analytics Fix**: Streaming response metadata (model, tokens, cost) now correctly parsed for Anthropic and OpenAI. Tab names shown instead of UUIDs.
- **Debug Console Tab Labels**: Per-tab token and CTO sections now use repo-aware labels, and split sessions add a disambiguator when a tab title would otherwise collide.
- **Profile Auto-Switch Wired Up**: `evaluateRules()` now fires on directory change with git branch and process context
- **API Analytics Tab**: Debug console (Cmd+Shift+L) now shows per-provider cost, per-tab tokens, and aggregate totals
- **Hyperlink Protocols**: Clickable links now detect file://, ssh://, ftp://, sftp:// in addition to http/https
- **Clipboard Persistence + Search**: Clipboard history persists across restarts, supports substring search, cap raised to 1000 items
- **Unicode Ambiguous-Width Config**: Per-profile setting for East Asian ambiguous character width (1=single, 2=double) with Rust FFI support
- **Font Weight Setting**: Configurable NSFont weight (0=ultralight to 14=ultra-heavy)
- **JSON-RPC API Complete**: All 7 stubbed methods (list_tabs, get_tab, run_command, get_output, create_tab, close_tab, run_snippet) now implemented
- **Timeline Density Heatmap**: Minimap shows activity hotspots via bucketed opacity overlay
- **Remote Live Activity State**: Chau7 now projects one authoritative remote AI activity over the remote-control channel so the iPhone client can render a native Live Activity / Dynamic Island state for the most relevant task
- **Isolated Test App Builder**: Added a dedicated isolated app build that runs with its own bundle ID, home root, keychain prefix, logs, and app support directories for safe manual testing alongside the main app
- **MCP Terminal Key Tools**: Added `tab_press_key` for real terminal key events and `tab_submit_prompt` as an Enter-key convenience for interactive TUIs like Claude Code
- **Tab Bar Staleness Detection**: Watchdog now detects when NSHostingView becomes disconnected (preference keys stop firing) and forces recovery
- **Clickable File Paths**: Cmd+Click on file paths in terminal output to open in right panel editor (planned)
- **Runtime Turn Send for Adopted Sessions**: MCP clients can now send prompts through `runtime_turn_send` even when the runtime session was adopted from an existing tab

### Changed
- **Chau7 Remote Now Targets iOS 20**: Raised the Chau7 Remote app and widget deployment target from iOS 17.0 to iOS 20.0, and aligned the Rust terminal static-library build script with the same default minimum so Xcode and Cargo keep emitting compatible iPhone artifacts.
- **RTL Layout Direction at All Hosting Sites**: `.localized()` now applied at every `NSHostingView`/`NSHostingController` boundary (13 sites), propagating layout direction to all SwiftUI views. Previously only 4 settings views had it. Removed redundant inner `.localized()` from settings child views that now inherit from their hosting root.
- **Complete i18n Translation Coverage**: Filled all pre-existing translation gaps — French cognates reviewed (6 keys updated: snippets, tags, tokens), Arabic statusBar namespace fully translated (38 keys: session states, timeline events, tool names), Hebrew statusBar namespace fully translated (33 keys). All 4 locales now have zero English-identical values except for legitimate cognates and brand names.
- **Localize All Remaining Hardcoded Strings**: Wrap 75+ user-facing strings with L() across 16 files — NSMenuItem context menus (tab rename/close/move/group), terminal right-click menu, hover card section labels/status, agent dashboard, migration wizard, theme names, about settings, default tab titles, dev server names, and data explorer empty states.

### Fixed
- **Claude Strict Live-Tab Fallback**: When runtime-owned Claude session bindings are missing or stale, authoritative Claude events now fall back to a strict live-session resolver instead of dropping immediately. This recovers exact permission and waiting-input routing from current tab session metadata without reopening heuristic cross-tab matches.
- **Stale Style Delivery Suppression**: Tab-style delivery now checks whether an explicit target tab is still live before trying to style it, and quietly skips vanished tabs after exact-session recovery is exhausted. This removes spurious missing-tab warnings when a tab disappears between notification preparation and style execution.
- **Claude Exact Session Binding**: Claude notification routing now treats exact session IDs as authoritative even when the event cwd is a nested path under the tab repo root or when temporary live-tab metadata lacks `ai_provider=claude`. This prevents real `permission` and `waiting_input` events from dropping just because the tab and hook report slightly different working directories.
- **Notification Auto-Clear on Dead Tabs**: Delayed tab-style cleanup now checks whether the target tab still exists and retries once via exact session lookup before clearing. This removes follow-up `applyNotificationStyle ... not found` noise after a valid notification when a tab moved or closed.
- **Restored Session Prompt Fallback Leak**: Restored AI tabs now suppress terminal prompt `waiting_input` fallback as soon as their provider metadata is restored, not only after resume-prefill delivery. This stops startup tab highlights caused by restored Codex/Claude sessions before any real user command runs.
- **Notification Action Outcome Accounting**: Notification delivery no longer counts tab-scoped actions as successful just because they were requested. Focus, style, badge, and snippet actions now report real success/failure into the delivery ledger and logs, so a notification is always explainable end-to-end.
- **Bug Report Hardening**: Fixed rate limit bypass in relay `/issue` endpoint (DO errors no longer skip throttle), added title length cap, HTTPS enforcement on submission endpoint, removed AI session fallback that leaked all sessions, tab title path redaction, stale window reference cleanup on close, and background-thread terminal history capture.
- **Restore Prefill Notification Noise**: System-injected resume prefills no longer arm prompt-return `waiting_input` notifications during launch/restore. Fallback waiting-input delivery stays suppressed until a real user command runs after the restore flow.
- **Tailed `terminal_session` Notification Spam**: Terminal-session events replayed from the event log no longer re-enter user-facing notification delivery. They still appear in the unified event stream, but live notifications now only come from canonical ingress, not from tailed echoes.
- **History Monitor False Finishes**: Prompt-only Codex and Claude history entries no longer synthesize `finished` events after the idle timeout. History-monitor completions now require response-side activity instead of treating every new user prompt as completed work.
- **Default AI Notification Policy**: AI-facing notification defaults are now stricter. Finished, failed, and permission requests remain enabled by default, while noisy events-log passthrough triggers like `needs_validation`, custom `notification`, and wildcard `other` no longer ship enabled.
- **Runtime Failure Classification**: Non-success runtime exits now emit `failed` instead of generic `error`, so they follow the same default notification and tab-style policy as other AI task failures.
- **Persistent History Clear Ordering**: `clearAll()` now runs on the history queue so queued async inserts cannot repopulate the database after a wipe.
- **Stale Window State Cleanup**: Quitting after all overlay windows are hidden or closed now clears persisted tab/window state and backup files instead of restoring stale windows on next launch.
- **Native Text Pane Edit Shortcuts**: Cut, copy, and paste now try the focused responder first, restoring standard macOS shortcuts inside split-pane text editors before falling back to terminal behavior.
- **International Option Text Input**: Option-based programming characters such as brackets now flow through macOS text input instead of being forced into Meta/Alt escape sequences, fixing entry on international keyboard layouts.
- **TabResolver Session Precedence**: Notification routing now resolves exact AI session IDs before broad tool-label matching and most-recent fallback, which reduces ambiguous matches and helps Codex events reach the correct tab.
- **History Monitor Tab Routing**: Claude and Codex history-monitor idle/finished events now resolve their working directory from session metadata before notifying, so tab styling and notifications can target the correct repo tab.
- **Runtime Session Startup**: Newly created MCP runtime sessions now transition to `ready` after launch, and `attach_tab_id` sessions start usable immediately instead of staying stuck in `starting`.
- **MCP Command Filter Parsing**: Permission checks now split on background operators, tabs, and newlines, closing command-separator bypasses such as `cmd & dangerous` and multiline payloads.
- **Backend Launch Environment Validation**: Runtime backends now ignore invalid environment variable names before building shell launch strings, closing command injection through hostile JSON-RPC env keys.
- **Notification Identity Scoping**: Notification coalescing and rate limiting are now scoped by tab, session, or directory identity instead of only trigger/tool matching. One noisy tab no longer suppresses the same notification on another tab.
- **Approval Attention Lifecycle**: Persistent approval styling now clears when the approval is actually resolved, and split-created terminal sessions inherit the same owner/callback wiring as the original pane so permission indicators do not get stuck.
- **File Conflict Notifications**: Cross-tab file conflicts now emit real `app.file_conflict` events for each affected tab, so the configured notification trigger and orange tab styling actually fire on first detection.
- **Data Explorer Refresh**: Reopening the singleton Data Explorer window now rebuilds its SwiftUI content instead of showing stale history and telemetry from the first time the window was opened.
- **Session Explorer Metadata**: Session rows now derive provider and repo from the latest run for that session instead of SQLite's arbitrary non-grouped values, fixing incorrect badges in the Sessions explorer.
- **AI Tool Detection**: Fixed false positive detecting "Cline" on Claude Code sessions — bare `cline` pattern matched substrings. Command-based detection now gates output pattern scanning to prevent race conditions.
- **Dangerous Command Guard Hardening**: Unicode homoglyph detection, multiline paste protection, per-directory allowlists
- **MCP Audit-Only Mode**: New `auditOnly` permission mode allows execution but logs for review. Per-agent profile scoping via agentAllowlist.
- **Process Exit Confirmation**: Cmd+Q now lists running process names and asks for confirmation before quitting
- **Idle Tab Event Spam**: `HistoryIdleMonitor` now fires idle exactly once per session — heartbeat entries no longer reset the dedup flag. Scheduler backs off to the stale deadline for already-idle sessions.
- **Redundant Tab Highlights**: Notification executor tracks applied presets per tab and skips re-applies when the same style is already active with a pending auto-clear timer.
- **MCP `tab_output` Line Cap**: Raised from 5000 to 10000 to match default scrollback depth
- **Claude Code JSONL Discovery**: Provider now scans session root directory when `subagents/` is empty, supporting older Claude Code versions
- **Shell Termination Timeouts**: AI sessions get longer grace periods (3s+2s) vs plain shells (1s+0.5s) to avoid SIGKILL escalation during cleanup
- **Tab Restoration for Background Tabs**: Tabs outside the nearby rendering range now delegate prefill to the session level instead of burning 55s of retries
- **Claude Code Prompt Submission via MCP**: `tab_send_input` remains raw text while the new keypress path now sends real Enter-style terminal input, fixing prompt submission in TUIs that distinguish pasted newlines from the Return key
- **Isolated Test App Startup**: Disabled notification-center initialization in isolated mode and corrected the embedded isolated-home launcher path to prevent startup crashes
- **AI Tool Detection**: Fixed false positive detecting "Cursor" on Codex sessions - patterns now more specific to avoid matching generic text like "cursor position"
- **Build Errors**: Fixed Swift 6 actor isolation error in `handleOutput()` and optional binding on non-optional Data
- **Tab Reordering Preview**: Fixed dragged tabs causing sibling tabs to slide early with a visible offset in the toolbar
- **Phantom Window on Launch**: Closed windows no longer reappear on relaunch — disabled macOS native state restoration (`isRestorable = false`) and hardened the save filter with explicit hidden-window tracking

### Changed
- **SwiftTerm References Removed**: All docs, README, architecture diagrams, and code comments now reference the native Rust terminal backend. `SWIFTTERM_FORK.md` deleted. `ARCHITECTURE.md` dependency table updated from SwiftTerm to swift-atomics.
- **RTK License Provenance**: `UPSTREAM-SYNC.md` now documents the MIT/Apache-2.0 ambiguity in RTK upstream and the dual notice file strategy.
- **CI gofmt Check**: `ci-lib.sh` gofmt check now uses explicit binary paths to avoid PATH shadowing.
- **Canonical Notification Coverage for All Sources**: The provider adapter layer now covers every notification source, including shell, app, terminal-session, history-monitor, events-log, and API-proxy events. The shared notification system no longer has pass-through sources outside the canonical adapter boundary.
- **Single Notification Ingress Handoff**: `AppModel` now ingests events once and hands accepted canonical events directly to `NotificationManager`, eliminating the previous double-ingest path between the unified event stream and notification delivery.
- **Strict Notification Delivery Boundaries**: Notification ingress now runs through one shared adapter-backed contract, and tab-targeting actions (`styleTab`, `badgeTab`, `focusTab`, snippet insertion, persistent-style clearing) require an explicitly resolved `tabID`. Notification delivery no longer falls back to late `TabResolver` heuristics inside overlay styling or NotificationCenter side channels.
- **Provider Adapter Notification Layer**: AI provider events are now canonicalized before they enter the shared notification stream. App-level event publishing, event-log tailing, and Claude hook delivery now all flow through provider adapters so settings, history, and tab styling operate on one semantic event model instead of mixed raw provider events.
- **Canonical Notification Name Normalization**: Shared semantic notification mapping now preserves word boundaries when normalizing provider hook names, so values like `permission prompt`, `idle-prompt`, and `auth success` consistently map onto the canonical trigger keys used by adapters and settings.
- **Canonical Notification Ingress**: Provider events are now canonicalized before the delivery ledger and coalescing queue record them, so notification history, debug views, and timeline surfaces keep canonical semantics plus raw-type notes instead of mixing raw provider event names into shared state.
- **Claude Hook Ownership**: Claude `notification` hooks are now the sole user-facing owner for waiting-input and attention-required delivery. Raw Claude `response_complete` events are treated as state-only and no longer light up tabs or fire notifications by themselves.
- **Notification Routing Hardening**: Core AI attention events (`finished`, `failed`, `permission`) now prefer authoritative runtime/hook producers, retry exact routing before fallback, and suppress later fallback duplicates when an authoritative delivery already fired for the same session/tab.
- **AI Notification Settings Simplification**: Notifications settings now open on an AI-first overview with direct controls for Finished, Failed, and Permission Request behavior. The raw trigger/source matrix remains available under Advanced instead of leading the screen.
- **Settings UX Overhaul**: 15 UX fixes — separate Font & Colors / Display reset, Tabs reset button, configurable idle tab threshold (1-60 min), LLM settings with proper help text, mouse settings above shortcuts table, consolidated Input reset, ligatures toggle promoted, SSH Profiles elevated, MCP Appearance before Profiles, Persistent History at top and defaulting to on, Token Optimization "How It Works" visible when off, AI Detection actionable-first layout, Render Test Image feedback
- **Chau7 Remote Branding**: The iPhone app now uses the Chau7 dock icon and in-app branding assets so macOS and iOS share the same visual identity.
- **Queued Terminal Input Ordering**: Terminal sessions now preserve order between queued raw text input and queued key presses when a tab is created or restored before its view attaches
- **Runtime Path Isolation**: Chau7-owned paths and keychain service names can now be redirected through `RuntimeIsolation`, allowing safe test builds without touching the main app's storage
- **Output Detection Patterns**: Made patterns more specific (URLs with slashes, version strings, box-drawing banners) to reduce false positives

---

## [0.5.0] - 2026-01-21

### Added
- **Tab Notification Styling**: New `TabNotificationStyle` with color, italic, bold, pulse, and icon properties
  - Predefined styles: `.waiting`, `.error`, `.success`, `.attention`
  - Integration with notification action system (`styleTab` action type)
  - Auto-clear timer support with race condition prevention

- **Snippet Variable Improvements**:
  - Picker support: `${input:name:opt1|opt2|opt3}` for single-select dropdowns
  - Multi-select support: `${multiselect:name:opt1|opt2|opt3}` with toggle buttons
  - FlowLayout for multi-select buttons

- **Manual Tab Bar Recovery**: Window menu → "Refresh Tab Bar" (Cmd+Option+R)

### Fixed
- **Major Tab Bar Resilience** (4 architectural fixes):
  1. Cache NSHostingView in TabBarToolbarDelegate - prevents state loss on toolbar recreation
  2. Visibility-based recovery - detects "rendered but invisible" tabs via geometry
  3. Stable view identity with UnifiedTabButton - prevents SwiftUI view recreation
  4. Model-owned watchdog lifecycle - runs regardless of view lifecycle events

- **Debug Console**: Fixed empty logs issue - category filter now allows logs without tags
- **Snippet Variable Dialog**: Fixed crash from ForEach indices binding - uses identity-based bindings

---

## [0.4.0] - 2026-01-20

### Added
- **Tab Bar Watchdog**: Timer-based health monitoring with automatic recovery
  - Reports rendered tab count from view to model
  - Limits refresh attempts to 3 to prevent log spam
  - Thread-safe with `dispatchPrecondition`

- **Smart Scroll**: Preserves user's scroll position when new output arrives
  - Only auto-scrolls if user is at/near bottom of terminal
  - New `isSmartScrollEnabled` setting (default: true)

- **Enhanced Logging System** (`LogEnhanced`):
  - 11 categories: App, Tabs, Terminal, Session, Network, Performance, etc.
  - Structured JSON output option
  - Correlation IDs for async operation tracing
  - `PerfTracker` for performance measurement
  - Memory pressure monitoring
  - OSLog integration for Console.app

- **Debug Console Improvements**:
  - Level filter chips (TRACE, INFO, WARN, ERROR)
  - Category filter chips with emojis
  - Quick presets ("All", "Errors Only")
  - Entry counter and memory display

### Fixed
- **Tab Bar Crash**: Removed `.drawingGroup(opaque: false)` causing Metal render corruption
- **ProxyManager Concurrency**: Fixed race condition (DispatchQueue.global → .main)
- **14 Build Warnings**: Unused vars, var→let, discarded results

### Changed
- **Logging Defaults**: Restored critical logs from TRACE to INFO (dev server, AI detection, stuck detection)
- **FileTailer Buffer**: Increased from 1MB to 4MB for verbose Codex output
- **Stale Timeout**: Reduced from 600s to 180s (3 min) for faster session close detection
- **History Idle Notification**: Disabled by default (was noisy)

---

## [0.3.0] - 2026-01-19

### Added
- **Tab Reordering**: Drag-and-drop tabs to reorder
- **Terminal Context Menu**: Right-click menu with common actions
- **Notification Event System**:
  - `ShellEventDetector` for shell events (exit codes, patterns, long-running commands)
  - `AppEventEmitter` for app events (scheduled, inactivity, memory pressure)
  - `NotificationActionExecutor` for executing trigger actions
  - Thread safety with serial queues and rate limiting
  - Memory hysteresis to prevent alert flooding

### Fixed
- **Terminal Focus**: Focus returns to terminal after snippet selection
- **Git Badge**: Fixed git icon/branch not showing on new tabs - use `updateCurrentDirectory()` instead of direct property assignment
- **Text Selection Bugs**:
  - `lastSelectionText` not clearing when user clicks to deselect
  - Mouse state not cleared when mouseUp is outside bounds/window
  - Lowered drag threshold from 3px to 1.5px for better detection

### Changed
- Keyboard shortcut updates

---

## [0.2.1] - 2026-01-15

### Added
- **v1.3 Shell Integration**: CLI header injection for AI tool detection
- **v1.2 Baseline Metrics**: Display in Swift UI with token savings estimation

### Fixed
- **v1.2 Code Review Bugs**:
  - Task assessments now forward to Mockup analytics
  - IPC notifications include TokensSaved from baseline
  - Mockup client wired to task manager

---

## [0.2.0] - 2026-01-14

### Added
- **API Proxy**: LLM token analytics and cost tracking
  - Intercepts API calls to track usage
  - Per-session and aggregate statistics

- **v1.1 Task Lifecycle Management**:
  - Task state machine (pending → running → completed/failed)
  - Automatic task detection from terminal output
  - Task duration tracking
  - Tests and UI wiring

- **Terminal Header Box**: Visual indicator for active AI sessions

### Fixed
- Overlay layout issues

---

## [0.2.0] - 2026-01-13

"One proud foot of code" release

### Added
- Complete settings system with all features wired
- Session handling improvements
- Settings layout refactoring

---

## [0.1.0] - 2026-01-11

Initial development release

### Added
- **Core Terminal**:
  - Terminal emulation
  - Startup line display before shell prompt
  - Terminal defaults wiring

- **AI CLI Detection**:
  - Automatic detection of Claude, Codex, Gemini, ChatGPT, Copilot, Aider, Cursor
  - Command-based detection from input
  - Output pattern detection for missed commands
  - Custom detection rules support

- **Snippets System**:
  - Template expansion with variables
  - `${input:name}`, `${input:name:default}` syntax
  - Quick-select keys (1-9)
  - Three scope levels: Global, Profile, Tab

- **Tab Management**:
  - Multiple tabs with Cmd+T/Cmd+W
  - Tab colors per AI tool
  - Tab renaming

- **Overlay Mode**:
  - Dropdown terminal (like iTerm2 hotkey window)
  - UX improvements

- **Split Panes**:
  - Horizontal and vertical splits
  - Text editor in right panel

- **Settings**:
  - Comprehensive settings UI
  - Import/export configuration

### Technical
- SwiftUI-based architecture
- macOS 13+ (Ventura) minimum
- Swift 5.9+ required

---

## Version History Summary

| Version | Date | Highlights |
|---------|------|------------|
| 0.5.37 | 2026-06-19 | Selecting a tab now drains any queued resume prefill on that tab's terminal sessions, so a `claude --resume` / `codex resume` that was waiting on a cold-boot shell appears the moment the user looks at the tab |
| 0.5.36 | 2026-06-19 | Resume prefill queued by restore now falls back from the eager 0.3-3s retry backoff to a 5s heartbeat after retry 20 instead of silently abandoning the pending text, so a cold-boot tab whose shell takes longer than ~30s to emit OSC 133 still gets its `claude --resume` / `codex resume` inserted once the prompt arrives |
| 0.5.35 | 2026-06-19 | Restore-time `reResolveResumeCommand` refuses to fabricate identity from cwd alone when the saved pane has no provider, session id, or command — and dedups its on-disk candidate against session ids already claimed by sibling tabs in the same restore set — so two tabs sharing a directory never come back with the same `claude --resume <id>` |
| 0.5.34 | 2026-06-19 | The AI agent display chain collapsed to a single canonical field: `aiDisplayAppName` reads only `lastAIProvider`, and the process-tree subscription writes through to it on every live detection, so the tab logo stays correct across detection, exit, and restore without a four-rung fallback |
| 0.5.33 | 2026-06-19 | The AI agent logo on a restored tab now stays legible against the dark tab background when the AI process has exited, instead of fading to a near-invisible 0.35 opacity |
| 0.5.32 | 2026-04-04 | App termination now reuses a recent cached multi-window snapshot instead of re-exporting every visible tab during quit, reducing synchronous shutdown stalls and beachball risk |
| 0.5.31 | 2026-04-04 | Ambiguous same-repo Codex save-time resolution now preserves a tab's explicit session metadata instead of clearing it, so restored tabs can keep their last-known resume command |
| 0.5.30 | 2026-04-03 | Localization bundles now include the missing shipped UI strings that were still being requested from Swift source, reducing fallback-to-key behavior across English, Arabic, French, and Hebrew |
| 0.5.29 | 2026-04-03 | Public docs now have a canonical ownership map, stale onboarding duplicates and planning artifacts were removed, and staged doc checks reject absolute filesystem links, stale repo URLs, and TODO markers in the public README |
| 0.5.28 | 2026-04-02 | Codex resume metadata now clears claimed stale explicit session IDs when no deterministic replacement exists, preventing repeated save/restore conflicts across same-repo tabs |
| 0.5.27 | 2026-04-02 | Tab-style delivery now revalidates stale explicit tab IDs against an exact live session match before failing, so banners can still highlight the recovered tab after window/tab registration drift |
| 0.5.26 | 2026-04-02 | Authoritative Claude notification events now keep exact runtime/session binding only, and fail closed instead of inheriting heuristic tab resolution when the owning tab is ambiguous |
| 0.5.25 | 2026-04-02 | Amp is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.24 | 2026-04-02 | Mentat is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.23 | 2026-04-02 | Goose is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.22 | 2026-04-02 | Devin is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.21 | 2026-04-02 | Amazon Q is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.20 | 2026-04-02 | Cody is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.28 | 2026-06-19 | Restore-time Codex re-resolution now anchors its day-directory scan at the saved activity timestamp (not at "today") and walks up to 14 day folders, so tabs last used a week+ ago whose transcripts live in older day folders can be recovered — closes the gap behind the "I ran the new fix and it still didn't work" report; live-detection code paths keep the original 3-day narrow window |
| 0.5.27 | 2026-06-19 | Restore-time AI session re-resolution now also handles tabs whose autosave captured a fully-empty identity (provider AND session AND command all nil) — scans both Claude and Codex transcript directories for the saved working directory, picks whichever has a transcript closer to the saved activity timestamp (or the newest transcript when no timestamps survived), and reconstructs the right `claude --resume <id>` / `codex resume <id>` from the result |
| 0.5.26 | 2026-06-17 | Side-panel text editor defaults to source view (not the runbook preview) when opening a markdown file, and the runbook view now actually renders inline markdown — `**bold**`, `*italic*`, `` `inline code` ``, `[links](url)` show as styled glyphs instead of literal characters; code blocks stay verbatim |
| 0.5.25 | 2026-06-17 | Right-click → "Move to Idle Tabs" now works on the currently selected tab (switches to a neighbor first, then idles the original) instead of silently no-op'ing, and the idle dropdown re-evaluates immediately on manual move because its predicate now reads the observable `suspendedTabIDs` signal |
| 0.5.24 | 2026-06-17 | AI provider logos stay solid on tabs whose AI process is still in the live process tree even after prompt-return clears `activeAppName` — fixes the post-corroboration-tightening regression where Mockup tabs running Codex / Claude rendered the logo at 0.35 opacity (or dropped to no logo) despite the agent still running |
| 0.5.23 | 2026-06-17 | Tab restore now re-resolves a real Claude/Codex session ID from the on-disk transcript files when the autosaved pane state has no resume command (synthetic identity at save time) — recovers `claude --resume <id>` / `codex resume <id>` prefill for tabs that previously came back blank after restart |
| 0.5.22 | 2026-06-16 | Warm-idle tabs flush their scrollback ring to disk losslessly (ANSI/SGR preserved) and shrink to the viewport floor without changing render phase, then restore the full ring with colors intact on reselection — meaningful memory headroom on long-lived sessions without re-pour artifacts |
| 0.5.21 | 2026-06-16 | Resume-prefill directory ownership check now canonicalizes both expected and live paths via symlink resolution, tilde expansion, and standardization so `/var` ↔ `/private/var`, trailing slashes, and historical `~/proj` saved states no longer trigger spurious rejection |
| 0.5.20 | 2026-06-16 | Resume-prefill validation tolerates unresolved AI identity during the post-launch corroboration window so `claude --resume` / `codex resume` prefills are no longer silently lost when detection lags |
| 0.5.19 | 2026-04-02 | ChatGPT is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.18 | 2026-04-02 | Gemini is now a first-class normalized AI notification source with dedicated triggers, settings coverage, and source labeling |
| 0.5.17 | 2026-04-02 | Codex notify-hook events now export the owning overlay tab UUID, and authoritative stale tab IDs are corrected via exact session binding before notification delivery |
| 0.5.16 | 2026-04-02 | Arabic, French, and Hebrew localizations now include the new acknowledgments/about stack summary, license summary, and open-acknowledgments strings |
| 0.5.15 | 2026-04-02 | The website compare page now points directly at the hosted Chau7 DMG download and the shared footer test count reflects the latest suite size |
| 0.5.14 | 2026-04-02 | The issue-intake relay now serves a small landing page on issues.chau7.sh while keeping POST issue submission at the root endpoint for the app |
| 0.5.13 | 2026-04-02 | Restore-time shell commands now preserve waiting-input suppression, notification action delegates return real cross-window outcomes, and bug-report issue intake defaults to issues.chau7.sh |
| 0.5.12 | 2026-04-02 | Pre-release DMG packaging now defaults to an Apple Silicon artifact with a styled drag-to-install layout, removes duplicate proxy bundling, and keeps the larger universal helper build optional |
| 0.5.11 | 2026-04-02 | Claude runtime binding now fails closed on ambiguous same-repo tabs and uses exact tab session metadata before adopting or routing notification events |
| 0.5.9 | 2026-04-01 | Transcript-derived Claude/Codex run telemetry can now be rebuilt in place from the debug console to repair historical token corruption |
| 0.5.10 | 2026-04-02 | Codex notify hook installation now preserves existing user hooks, retains authoritative opaque thread IDs, and only disables prompt fallback when the Codex hook is actually installed |
| 0.5.8 | 2026-04-01 | Debug analytics now separates proxy API-call data from AI run telemetry, and proxy settings expose explicit OpenAI-compatible routing control |
| 0.5.7 | 2026-04-01 | Transcript-derived AI run metrics now use canonical token fields, run-local slicing, Claude usage deduplication, and invalidation of implausible historical totals |
| 0.5.6 | 2026-03-29 | Remote relay control frames now require encryption after handshake, and remote push registration uses HTTP(S) relay endpoints instead of websocket URLs |
| 0.5.5 | 2026-03-29 | Runtime Claude events now bind to exact session IDs and preserve multiple same-directory agent tabs without cwd collisions |
| 0.5.4 | 2026-03-29 | History store clears now serialize with queued async writes so pending inserts cannot resurrect deleted rows |
| 0.5.3 | 2026-03-29 | Reopen Closed Tab now preserves tab identity metadata, including tab ID, creation time, and repo grouping |
| 0.5.2 | 2026-03-29 | Shell runtime launch preserves argument boundaries; notification pipeline respects disabled single-action rules |
| 0.5.1 | 2026-03-19 | Richer remote approval context on iPhone: directory, recent command, project/branch, and MCP source notes |
| 0.5.0 | 2026-01-21 | Tab notification styling, major tab bar fixes |
| 0.4.0 | 2026-01-20 | Smart scroll, watchdog recovery, enhanced logging |
| 0.3.0 | 2026-01-19 | Tab reordering, notification events, selection fixes |
| 0.2.1 | 2026-01-15 | Shell integration, baseline metrics |
| 0.2.0 | 2026-01-14 | API proxy, task lifecycle, terminal header |
| 0.1.0 | 2026-01-11 | Initial release with core features |
