//! Canonical command order. The palette and settings consume the same action tree.
use super::*;
use crate::commands::{ManageSnippets, ShowSshManager};
use chau7_next_core::data_root::{APP_NAME, PRODUCTION_CHANNEL};
use gpui::{Menu, MenuItem, SystemMenuType};
use gpui_kit::component::input;
pub(crate) fn needs_edit_validation(action: &dyn Action) -> bool {
    action.partial_eq(&input::Copy)
        || action.partial_eq(&input::Paste)
        || action.partial_eq(&PasteEscaped)
}

pub(crate) fn edit_enabled(action: &dyn Action, window: &gpui::Window, cx: &gpui::App) -> bool {
    use gpui::Focusable;
    if !needs_edit_validation(action) {
        return true;
    }
    let Some(view) = crate::workspace::AppData::live(cx)
        .into_iter()
        .find(|(h, _)| *h == window.window_handle())
        .and_then(|(_, ws)| ws.read(cx).selected_panes())
        .and_then(|panes| panes.read(cx).focused_view())
    else {
        return true;
    };
    let terminal = view.read(cx);
    if !terminal.focus_handle(cx).is_focused(window) {
        return true;
    }
    if action.partial_eq(&input::Copy) {
        return terminal.selection_for_copy(cx).is_some();
    }
    cx.read_from_clipboard().and_then(|i| i.text()).is_some()
}
fn item(name: impl Into<gpui::SharedString>, action: impl Action) -> MenuItem {
    MenuItem::action(name, action)
}
fn sep() -> MenuItem {
    MenuItem::separator()
}

#[derive(Default, Clone, PartialEq)]
pub struct MenuState {
    pub position: crate::settings::TabBarPosition,
    pub can_collapse: bool,
    pub can_expand: bool,
    pub visible_numbers: Option<Vec<TabId>>,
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
        sub(
            "Tab Bar Position",
            crate::settings::TabBarPosition::ALL
                .into_iter()
                .map(|p| item(p.label(), SetTabBarPosition(p)).checked(p == state.position))
                .collect(),
        ),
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
        item("Show Previous Tab", PreviousTab).disabled(s.tabs.len() < 2),
        item("Show Next Tab", NextTab).disabled(s.tabs.len() < 2),
    ];
    if !s.tabs.is_empty() {
        items.push(sub(
            "Select Tab",
            s.tabs
                .iter()
                .enumerate()
                .map(|(i, (id, name))| {
                    let number = match &s.visible_numbers {
                        None => Some(i),
                        Some(visible) => visible.iter().position(|v| v == id),
                    };
                    match number {
                        Some(n) => item(name.clone(), SelectTabNumber(n + 1)),
                        None => item(name.clone(), ActivateTab(*id)),
                    }
                    .checked(Some(*id) == s.selected)
                })
                .collect(),
        ));
    }
    items.extend([
        sep(),
        item("Rename Tab…", RenameTab),
        item("Tab Color…", ShowTabColorPicker),
        sep(),
        item("Move Tab Left", MoveTabLeft).disabled(s.tabs.len() < 2),
        item("Move Tab Right", MoveTabRight).disabled(s.tabs.len() < 2),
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
    items.extend([
        sep(),
        item("Collapse All Repository Groups", CollapseAllGroups).disabled(!s.can_collapse),
        item("Expand All Repository Groups", ExpandAllGroups).disabled(!s.can_expand),
    ]);
    menu("Tabs", items)
}
pub(crate) fn category(lang: chau7_next_core::l10n::Lang, name: &str) -> String {
    let key = match name {
        "File" => "menu.file",
        "Edit" => "menu.edit",
        "View" => "menu.view",
        "Terminal" => "menu.terminal",
        "Tabs" => "palette.category.tabs",
        "Window" => "menu.window",
        "Help" => "menu.help",
        _ => return name.to_owned(),
    };
    chau7_next_core::l10n::localized(lang, key, name)
}

fn localize_menus(menus: Vec<Menu>, lang: chau7_next_core::l10n::Lang) -> Vec<Menu> {
    use chau7_next_core::l10n::translate;
    fn menu(m: Menu, lang: chau7_next_core::l10n::Lang, top: bool) -> Menu {
        let keep = matches!(
            m.name.as_ref(),
            "Select Tab" | "Recently Closed Tabs" | "Move Tab to Window"
        );
        let name = if top {
            category(lang, &m.name)
        } else {
            translate(lang, &m.name)
        }
        .into();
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
    fn selection_survives_translation_and_state_changes() {
        use chau7_next_core::l10n::Lang;
        let mut state = MenuState {
            tabs: vec![(11, "File".into()), (42, "View".into())],
            selected: Some(42),
            ..Default::default()
        };
        for selected in [42, 11] {
            state.selected = Some(selected);
            let groups = localize_menus(vec![tabs(&state)], Lang::Fr);
            assert_eq!(category(Lang::Fr, "Edit"), "Édition");
            assert_eq!(category(Lang::Fr, "Window"), "Fenêtre");
            let rows = groups[0]
                .items
                .iter()
                .find_map(|m| match m {
                    MenuItem::Submenu(menu) => Some(&menu.items),
                    _ => None,
                })
                .unwrap();
            for (row, (id, label)) in rows.iter().zip(&state.tabs) {
                let MenuItem::Action { name, checked, .. } = row else {
                    panic!("expected tab")
                };
                assert_eq!(name.as_ref(), label.as_str());
                assert_eq!(*checked, *id == selected);
            }
        }
    }

    #[test]
    fn menu_structure_and_safety() {
        let menus = app_menus(&MenuState::default());
        let lang = chau7_next_core::l10n::current();
        assert_eq!(
            menus.iter().map(|m| m.name.to_string()).collect::<Vec<_>>(),
            [
                APP_NAME, "File", "Edit", "View", "Terminal", "Tabs", "Window", "Help"
            ]
            .map(|name| category(lang, name))
        );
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
