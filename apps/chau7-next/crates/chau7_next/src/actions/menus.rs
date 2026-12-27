//! Canonical command order. The palette and settings consume the same action tree.
use super::*;
use crate::commands::{ManageSnippets, ShowSshManager};
use chau7_next_core::data_root::{APP_NAME, PRODUCTION_CHANNEL};
use gpui::{Menu, MenuItem, SystemMenuType};
use gpui_kit::component::input;
fn item(name: impl Into<gpui::SharedString>, action: impl Action) -> MenuItem {
    MenuItem::action(name, action)
}
fn sep() -> MenuItem {
    MenuItem::separator()
}

#[derive(Default, Clone, PartialEq)]
pub struct MenuState {
    pub owner: Option<EntityId>,
    pub tabs: Vec<(TabId, String)>,
    pub selected: Option<TabId>,
    pub closed: Vec<(uuid::Uuid, String)>,
    pub windows: Vec<(EntityId, String)>,
    pub minimal: bool,
    pub broadcast: bool,
    pub excluded: bool,
    pub grouped: bool,
    pub repo: bool,
    pub split: bool,
    pub fullscreen: bool,
}

fn menu(name: &str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.to_string().into(),
        items,
        disabled: false,
    }
}
fn sub(name: &str, items: Vec<MenuItem>) -> MenuItem {
    MenuItem::submenu(menu(name, items))
}
pub fn app_menus(state: &MenuState) -> Vec<Menu> {
    let mut app = vec![
        item(format!("About {APP_NAME}"), ShowAbout),
        sep(),
        item("Check for Updates…", CheckUpdates),
        item("Release Notes", ReleaseNotes),
        sep(),
        item("Settings…", OpenSettings),
        sub(
            "Configuration",
            vec![
                item("Open Configuration File", OpenConfigFile),
                item("Reload Settings", ReloadConfig),
            ],
        ),
        sep(),
    ];
    if cfg!(target_os = "macos") {
        app.extend([
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            sep(),
        ]);
    }
    app.extend([
        item(format!("Hide {APP_NAME}"), HideApp),
        item("Hide Others", HideOtherApps),
        item("Show All", ShowAllApps),
        sep(),
        item(format!("Quit {APP_NAME}"), Quit),
    ]);
    let mut file = vec![
        item("New Window", NewWindow),
        item("New Tab", NewTab),
        item("Reopen Closed Tab", ReopenClosedTab).disabled(state.closed.is_empty()),
    ];
    if !state.closed.is_empty() {
        file.push(sub(
            "Recently Closed Tabs",
            state
                .closed
                .iter()
                .map(|(id, name)| item(name.clone(), ReopenById(*id)))
                .collect(),
        ));
    }
    file.extend([
        sep(),
        item("Connect via SSH…", ShowSshHosts),
        item("Manage SSH Connections…", ShowSshManager),
        sep(),
        item("Close Pane", ClosePane).disabled(!state.split),
        item("Close Tab", CloseTab),
        item("Close Other Tabs", CloseOtherTabs).disabled(state.tabs.len() < 2),
        item("Close Window", CloseWindow),
        sep(),
        item("Import Terminal Profiles…", ImportTerminalProfiles),
        item("Export Terminal Text…", ExportText),
        sep(),
        item("Print Terminal…", PrintTerminal),
    ]);
    let edit = vec![
        item("Undo", input::Undo),
        item("Redo", input::Redo),
        sep(),
        item("Cut", input::Cut),
        item("Copy", input::Copy),
        item("Paste", input::Paste),
        item("Paste Escaped", PasteEscaped),
        item("Clipboard History…", ShowClipboardHistory),
        sep(),
        item("Select All", input::SelectAll),
        sep(),
        sub(
            "Find",
            vec![
                item("Find…", ToggleSearch),
                item("Find Next", FindNext),
                item("Find Previous", FindPrevious),
                sep(),
                item("Use Selection for Find", UseSelectionForFind),
            ],
        ),
        sep(),
        item("Append Selection to Editor", AppendSelectionToEditor),
    ];
    let mut view = vec![
        item("Command Palette…", ToggleCommandPalette),
        sep(),
        item("Increase Font Size", IncreaseFontSize),
        item("Decrease Font Size", DecreaseFontSize),
        item("Reset Font Size", ResetFontSize),
        sep(),
        item("Minimal Mode", ToggleMinimalMode).checked(state.minimal),
        sep(),
        item("Show Text Editor", OpenTextEditor),
        item("Show File Preview", OpenFilePreview),
        item("Show Repository", OpenRepositoryPane),
        item("Show Changed Files", ShowChangedFiles),
        item("Show Working Tree Diff", OpenDiffViewer).disabled(!state.repo),
        sep(),
        sub(
            "Inspect",
            vec![
                item("Data Explorer", DataExplorer),
                item("Terminal Analytics", ShowTerminalAnalytics),
                item("Session Timeline", ShowSessionTimeline),
                item("AI Terminal Logs", crate::ai::log_view::ShowAiLogs),
            ],
        ),
    ];
    // AppKit inserts and localizes the native full-screen command at the bottom of View.
    if !cfg!(target_os = "macos") {
        view.extend([
            sep(),
            item(
                if state.fullscreen {
                    "Exit Full Screen"
                } else {
                    "Enter Full Screen"
                },
                ToggleFullScreen,
            ),
        ]);
    }
    let window = vec![
        item("Minimize", Minimize),
        item("Zoom", Zoom),
        sep(),
        item("Merge All Windows", MergeWindows).disabled(state.windows.is_empty()),
        sep(),
        item("Bring All to Front", BringAllToFront),
    ];

    let mut diagnostics = vec![
        item("Debug Console", ToggleDebugConsole),
        item("Refresh Tab Bar", RefreshTabBar),
        item("Force Refresh Tab", crate::commands::ForceRefreshTab),
    ];
    if !PRODUCTION_CHANNEL {
        diagnostics.extend([
            sep(),
            item("Load Demo Tabs", SeedDebugTabs),
            item("Feature Profiler", ShowFeatureProfiler),
        ]);
    }
    let help = vec![
        item(format!("{APP_NAME} Help"), ShowHelp),
        item(format!("Welcome to {APP_NAME}"), ShowWelcome),
        item("Keyboard Shortcuts…", ShowKeyboardShortcuts),
        sep(),
        item("Licenses & Acknowledgments", ShowTechnologyLicenses),
        sep(),
        item("Report an Issue…", ReportIssue),
        sub("Diagnostics", diagnostics),
    ];
    localize_menus(
        vec![
            menu(APP_NAME, app),
            menu("File", file),
            menu("Edit", edit),
            menu("View", view),
            terminal(state),
            tabs(state),
            menu("Window", window),
            menu("Help", help),
        ],
        chau7_next_core::l10n::current(),
    )
}

fn terminal(s: &MenuState) -> Menu {
    let mut items = vec![
        item("Split Right", SplitRight),
        item("Split Down", SplitDown),
        sep(),
        item("Focus Previous Pane", FocusPreviousPane).disabled(!s.split),
        item("Focus Next Pane", FocusNextPane).disabled(!s.split),
        sep(),
        item("Previous Input Line", PreviousInputLine),
        item("Next Input Line", NextInputLine),
        item("Scroll to Top", ScrollToTop),
        item("Scroll to Bottom", ScrollToBottom),
        sep(),
        item("Command History…", ShowCommandHistory),
        item("Insert Snippet…", ToggleSnippets),
        sub(
            "Snippets",
            vec![
                item("Manage Snippets…", ManageSnippets),
                item("Reload Snippets", crate::commands::ReloadSnippets),
                item(
                    "Migrate Snippets to Clean JSON",
                    crate::commands::MigrateSnippets,
                ),
            ],
        ),
        sep(),
        item("Add Bookmark", AddBookmark),
        item("Bookmarks…", ToggleBookmarks),
        sep(),
        item("Clear Screen", ClearScreen),
        item("Clear Scrollback", ClearScrollback),
        sep(),
        item(
            if s.broadcast {
                "Stop Broadcasting"
            } else {
                "Broadcast Input…"
            },
            ToggleBroadcast,
        )
        .checked(s.broadcast)
        .disabled(!s.broadcast && s.tabs.len() < 2),
    ];
    if s.broadcast
        && let Some(tab) = s.selected
    {
        items.push(item(
            if s.excluded {
                "Include in Broadcast"
            } else {
                "Exclude from Broadcast"
            },
            TabMenu {
                tab,
                op: TabMenuOp::ToggleBroadcastInclusion,
            },
        ));
    }
    menu("Terminal", items)
}

fn tabs(s: &MenuState) -> Menu {
    let mut items = vec![
        item("Show All Tabs…", TabOverview),
        item("Show Previous Tab", PreviousTab),
        item("Show Next Tab", NextTab),
    ];
    if !s.tabs.is_empty() {
        items.push(sub(
            "Select Tab",
            s.tabs
                .iter()
                .enumerate()
                .map(|(i, (id, name))| {
                    item(name.clone(), SelectTabNumber(i + 1)).checked(Some(*id) == s.selected)
                })
                .collect(),
        ));
    }
    items.extend([
        sep(),
        item("Rename Tab…", RenameTab),
        item("Tab Color…", ShowTabColorPicker),
        sep(),
        item("Move Tab Left", MoveTabLeft),
        item("Move Tab Right", MoveTabRight),
    ]);
    if let Some(tab) = s.selected {
        let op = |op| TabMenu { tab, op };
        let mut targets = vec![item("New Window", op(TabMenuOp::MoveToWindow(None)))];
        for (id, title) in &s.windows {
            targets.push(item(title.clone(), op(TabMenuOp::MoveToWindow(Some(*id)))))
        }
        items.push(sub("Move Tab to Window", targets));
        if s.grouped {
            items.push(item(
                "Remove from Repo Group",
                op(TabMenuOp::RemoveFromRepoGroup),
            ));
        } else if s.repo {
            items.push(sub(
                "Group",
                vec![
                    item("Add to Repo Group", op(TabMenuOp::AddToRepoGroup)),
                    item("Group All Same Repo", op(TabMenuOp::GroupAllSameRepo)),
                ],
            ));
        }
    }
    menu("Tabs", items)
}
fn localize_menus(menus: Vec<Menu>, lang: chau7_next_core::l10n::Lang) -> Vec<Menu> {
    use chau7_next_core::l10n::translate;
    fn menu(m: Menu, lang: chau7_next_core::l10n::Lang, _top: bool) -> Menu {
        let keep = matches!(
            m.name.as_ref(),
            "Select Tab" | "Recently Closed Tabs" | "Move Tab to Window"
        );
        let name = translate(lang, &m.name).into();
        let items = m
            .items
            .into_iter()
            .map(|item| match item {
                MenuItem::Action {
                    name,
                    action,
                    os_action,
                    checked,
                    disabled,
                } => MenuItem::Action {
                    name: if keep
                        && !action
                            .as_any()
                            .downcast_ref::<TabMenu>()
                            .is_some_and(|t| matches!(t.op, TabMenuOp::MoveToWindow(None)))
                    {
                        name
                    } else {
                        translate(lang, &name).into()
                    },
                    action,
                    os_action,
                    checked,
                    disabled,
                },
                MenuItem::Submenu(sub) => MenuItem::Submenu(menu(sub, lang, false)),
                MenuItem::SystemMenu(os) => {
                    MenuItem::os_submenu(translate(lang, &os.name), os.menu_type)
                }
                other => other,
            })
            .collect();
        Menu {
            name,
            items,
            disabled: m.disabled,
        }
    }
    menus.into_iter().map(|m| menu(m, lang, true)).collect()
}

pub(crate) fn visit(
    items: Vec<MenuItem>,
    prefix: &str,
    callback: &mut impl FnMut(String, Box<dyn Action>, bool),
) {
    for entry in items {
        match entry {
            MenuItem::Action {
                name,
                action,
                disabled,
                ..
            } => {
                let title = if prefix.is_empty() {
                    name.to_string()
                } else {
                    format!("{prefix} › {name}")
                };
                callback(title, action, disabled);
            }
            MenuItem::Submenu(sub) => visit(sub.items, &sub.name, callback),
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_structure_and_safety() {
        let menus = app_menus(&MenuState::default());
        assert_eq!(menus.len(), 8);
        let mut actions = vec![];
        for m in menus {
            assert!(!matches!(m.items.first(), Some(MenuItem::Separator)));
            assert!(!matches!(m.items.last(), Some(MenuItem::Separator)));
            visit(m.items, "", &mut |_, a, disabled| {
                actions.push((a, disabled))
            });
        }
        let contains = |a: &dyn Action| actions.iter().any(|(b, _)| b.partial_eq(a));
        assert_eq!(contains(&SeedDebugTabs), !PRODUCTION_CHANNEL);
        assert_eq!(contains(&ToggleFullScreen), !cfg!(target_os = "macos"));
        assert!(!contains(&AutoFillFromPasswords));
        assert!(contains(&input::Undo) && contains(&input::Redo) && contains(&input::Cut));
        for a in [
            &ReopenClosedTab as &dyn Action,
            &ToggleBroadcast,
            &ClosePane,
            &MergeWindows,
        ] {
            assert!(actions.iter().any(|(b, d)| *d && b.partial_eq(a)));
        }
    }
}
