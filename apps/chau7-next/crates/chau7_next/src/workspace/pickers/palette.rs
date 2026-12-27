//! Searchable commands from the same menu tree used by the system.
use chau7_next_core::shortcut_display::{Mods, format_keystroke};
use gpui::{Action, App, Window};
use gpui_kit::assets::IconName;

use crate::actions::*;
use crate::workspace::AppData;

/// The icon in front of a palette row (Swift: an SF Symbol).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) enum PaletteIcon {
    /// A Lucide icon close to the SF Symbol.
    Lucide(IconName),
    /// "Select Tab N": the digit in a circle (`N.circle`).
    Number(u8),
}

/// One palette entry.
pub(in crate::workspace) struct PaletteCommand {
    pub title: String,
    pub category: &'static str,
    pub icon: PaletteIcon,
    /// Shortcut as the keymap shows it (for example `⇧⌘N`).
    pub shortcut: Option<String>,
    pub action: Box<dyn Action>,
}

impl Clone for PaletteCommand {
    fn clone(&self) -> Self {
        Self {
            title: self.title.clone(),
            category: self.category,
            icon: self.icon,
            shortcut: self.shortcut.clone(),
            action: self.action.boxed_clone(),
        }
    }
}

pub(in crate::workspace) fn commands(window: &Window, cx: &mut App) -> Vec<PaletteCommand> {
    let state = &cx.global::<AppData>().menu_titles;
    let mut menus = app_menus(state);
    if cfg!(target_os = "macos") {
        menus[3].items.push(gpui::MenuItem::action(
            crate::l10n::tr(if window.is_fullscreen() {
                "Exit Full Screen"
            } else {
                "Enter Full Screen"
            }),
            ToggleFullScreen,
        ));
    }
    let mut out = Vec::new();
    use IconName as I;
    for (menu, (category, symbol)) in menus.into_iter().zip([
        ("Chau7", I::Info),
        ("File", I::SquarePlus),
        ("Edit", I::Copy),
        ("View", I::Search),
        ("Terminal", I::TextCursorInput),
        ("Tabs", I::Layers),
        ("Window", I::AppWindow),
        ("Help", I::Info),
    ]) {
        crate::actions::menus::visit(menu.items, "", &mut |title, action, disabled| {
            if disabled
                || action.partial_eq(&ToggleCommandPalette)
                || !crate::actions::menus::edit_enabled(action.as_ref(), window, cx)
                || (!window.is_action_available(action.as_ref(), cx)
                    && !cx.is_action_available(action.as_ref()))
            {
                return;
            }
            let icon = action
                .as_any()
                .downcast_ref::<SelectTabNumber>()
                .filter(|n| n.0 <= 9)
                .map_or(PaletteIcon::Lucide(symbol), |n| {
                    PaletteIcon::Number(n.0 as u8)
                });
            let shortcut = window
                .bindings_for_action(action.as_ref())
                .last()
                .map(|binding| {
                    binding
                        .keystrokes()
                        .iter()
                        .map(|k| {
                            let m = k.modifiers();
                            let mods = Mods {
                                control: m.control,
                                alt: m.alt,
                                shift: m.shift,
                                platform: m.platform,
                            };
                            format_keystroke(mods, k.key(), cfg!(target_os = "macos"))
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                });

            out.push(PaletteCommand {
                title,
                category,
                icon,
                shortcut,
                action,
            });
        });
    }
    out
}

pub(in crate::workspace) fn overview(cx: &App) -> Vec<PaletteCommand> {
    cx.global::<AppData>()
        .menu_titles
        .tabs
        .iter()
        .enumerate()
        .map(|(i, (id, name))| PaletteCommand {
            title: name.clone(),
            category: "Tabs",
            icon: if i < 9 {
                PaletteIcon::Number((i + 1) as u8)
            } else {
                PaletteIcon::Lucide(IconName::Layers)
            },
            shortcut: None,
            action: Box::new(ActivateTab(*id)),
        })
        .collect()
}
/// Palette search: the command title or its category, case-insensitive.
pub(in crate::workspace) fn matches(command: &PaletteCommand, query: &str) -> bool {
    let query = query.to_lowercase();
    let alias = match command
        .action
        .name()
        .rsplit("::")
        .next()
        .unwrap_or_default()
    {
        "SplitRight" => "split horizontal",
        "SplitDown" => "split vertical",
        "IncreaseFontSize" => "zoom in",
        "DecreaseFontSize" => "zoom out",
        "ShowHelp" => "documentation",
        _ => "",
    };
    query.is_empty()
        || alias.contains(&query)
        || command.title.to_lowercase().contains(&query)
        || command.category.to_lowercase().contains(&query)
        || crate::actions::menus::category(chau7_next_core::l10n::current(), command.category)
            .to_lowercase()
            .contains(&query)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(title: &str, category: &'static str) -> PaletteCommand {
        PaletteCommand {
            title: title.into(),
            category,
            icon: PaletteIcon::Number(1),
            shortcut: None,
            action: Box::new(NewTab),
        }
    }

    #[test]
    fn search_matches_title_or_category() {
        let c = command("Close Other Tabs", "File");
        assert!(matches(&c, ""));
        assert!(matches(&c, "other"));
        assert!(matches(&c, "FILE"));
        assert!(!matches(&c, "edit"));
    }
}
