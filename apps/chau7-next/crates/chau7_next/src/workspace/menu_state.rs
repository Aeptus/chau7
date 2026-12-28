use super::*;
use crate::actions::MenuState;

fn distinguish<T>(rows: &mut [(T, String)]) {
    let mut counts = std::collections::HashMap::new();
    for (_, title) in rows.iter() {
        *counts.entry(title.clone()).or_insert(0usize) += 1;
    }
    for (index, (_, title)) in rows.iter_mut().enumerate() {
        if counts[title.as_str()] > 1 {
            *title = format!("{}. {}", index + 1, title);
        }
    }
}

impl Workspace {
    fn destinations(&self, cx: &App) -> Vec<(TabId, String)> {
        let mut tabs = self
            .state
            .tabs()
            .iter()
            .map(|t| (t.id, self.tab_title(t.id, cx)))
            .collect::<Vec<_>>();
        distinguish(&mut tabs);
        tabs
    }
    pub(super) fn sync_window_menu(&self, cx: &mut Context<Self>) {
        let selected = self.state.selected();
        let current = selected.and_then(|id| self.state.get(id));
        let owner = cx.entity_id();
        let mut windows = AppData::live(cx)
            .into_iter()
            .filter(|(_, ws)| ws.entity_id() != owner)
            .map(|(_, ws)| {
                let id = ws.entity_id();
                let ws = ws.read(cx);
                (
                    id,
                    ws.state
                        .selected()
                        .map(|id| ws.tab_title(id, cx))
                        .unwrap_or_else(|| crate::l10n::tr("Window")),
                )
            })
            .collect::<Vec<_>>();
        distinguish(&mut windows);
        let mut closed = self
            .state
            .closed_tabs()
            .iter()
            .rev()
            .map(|t| {
                (
                    t.meta.uuid,
                    t.meta
                        .custom_title
                        .clone()
                        .or_else(|| {
                            std::path::Path::new(t.directory.as_deref()?)
                                .file_name()?
                                .to_str()
                                .map(String::from)
                        })
                        .unwrap_or_else(|| crate::l10n::tr("Terminal")),
                )
            })
            .collect::<Vec<_>>();
        distinguish(&mut closed);
        let titles = MenuState {
            owner: Some(owner),
            selected,
            tabs: self.destinations(cx),
            windows,
            closed,
            position: self.presentation.position,
            can_collapse: self
                .state
                .tabs()
                .iter()
                .any(|t| self.bar_group(t.id).is_some() && !self.is_folded(t.id)),
            can_expand: self.state.tabs().iter().any(|t| self.is_folded(t.id)),
            visible_numbers: Settings::get(cx)
                .tabs
                .numbered_shortcuts_visible_only
                .then(|| self.visible_numbers(AppData::now(cx))),
            minimal: Settings::get(cx).minimal_mode.enabled,
            broadcast: self.broadcast,
            excluded: selected.is_some_and(|id| self.broadcast_excluded.contains(&id)),
            grouped: selected.is_some_and(|id| self.bar_group(id).is_some()),
            repo: current
                .is_some_and(|t| t.presentation_git_root.is_some() || t.git_root.is_some()),
            split: self
                .selected_panes()
                .is_some_and(|p| p.read(cx).pane_count() > 1),
            fullscreen: false,
        };
        if cx.global::<AppData>().menu_titles == titles {
            return;
        }
        cx.global_mut::<AppData>().menu_titles = titles;
        cx.defer(|cx| {
            cx.set_menus(crate::actions::app_menus(
                &cx.global::<AppData>().menu_titles,
            ))
        });
    }
    pub(super) fn toggle_broadcast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.broadcast {
            self.broadcast = false;
            self.broadcast_excluded.clear();
            cx.notify();
            return;
        }
        let targets = self.destinations(cx);
        if targets.len() < 2 {
            return;
        }
        let detail = format!(
            "{} ({})\n{}",
            crate::l10n::tr(
                "Input will go to all listed tabs in this window. New tabs are excluded."
            ),
            targets.len(),
            targets
                .iter()
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
        let answer = crate::l10n::prompt(
            window,
            gpui::PromptLevel::Warning,
            "Start Broadcasting?",
            Some(&detail),
            &["Cancel", "Start Broadcasting"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await.ok() == Some(1) {
                let _ = this.update_in(cx, |this, _, cx| {
                    if !this.broadcast && targets == this.destinations(cx) {
                        this.broadcast_excluded.clear();
                        this.broadcast = true;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
    pub(super) fn merge_windows(&mut self, cx: &mut Context<Self>) {
        let target = cx.entity_id();
        cx.defer(move |cx| {
            for (_, source) in AppData::live(cx) {
                if source.entity_id() == target {
                    continue;
                }
                let ids = source.read(cx).state.tabs().iter().map(|t| t.id).collect();
                super::drag::move_tabs_to(source, ids, Some(target), cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn duplicate_titles_keep_identity() {
        let mut rows = [
            (10, "x".to_string()),
            (12, "y".to_string()),
            (7, "x".to_string()),
        ];
        super::distinguish(&mut rows);
        assert_eq!(
            rows,
            [(10, "1. x".into()), (12, "y".into()), (7, "3. x".into())]
        );
    }
}
