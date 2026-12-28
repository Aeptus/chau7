//! Per-window presentation only. Folding must never change session ownership,
//! the saved repo tags, activity, selection or broadcast membership.
use super::{Context, TabId, Workspace};
use crate::settings::{TabBarPosition, TabsSettings};
use chau7_next_core::tab_bar_layout::{self, TabBarLayoutItem as Item, TabBarLayoutTab};
use chau7_next_core::tabs_state::{TabMeta, TabsState};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct TabPresentation {
    pub position: TabBarPosition,
    pub folded: HashSet<String>,
    automatic: bool,
    exceptions: HashMap<TabId, String>,
    selected: Option<TabId>,
}

impl TabPresentation {
    fn key<'a>(&self, tab: &'a TabMeta) -> Option<&'a str> {
        if let Some(group) = tab.repo_group_id.as_deref() {
            return Some(group);
        }
        if !self.automatic {
            return None;
        }
        let root = tab
            .primary_git_root
            .as_deref()
            .or(tab.git_root.as_deref())
            .filter(|s| !s.is_empty())?;
        self.exceptions
            .get(&tab.id)
            .is_none_or(|s| s != root)
            .then_some(root)
    }
    fn sync(&mut self, state: &TabsState, settings: &TabsSettings) -> bool {
        let automatic = settings.tab_bar_position.vertical() && settings.sidebar_group_repos;
        let changed = self.position != settings.tab_bar_position || self.automatic != automatic;
        self.position = settings.tab_bar_position;
        self.automatic = automatic;
        self.exceptions.retain(|id, _| state.get(*id).is_some());
        self.folded.retain(|key| {
            state.tabs().iter().any(|t| {
                t.repo_group_id.as_ref() == Some(key)
                    || t.primary_git_root.as_ref() == Some(key)
                    || t.git_root.as_ref() == Some(key)
            })
        });
        if self.selected != state.selected() {
            self.selected = state.selected();
            if let Some(key) = self
                .selected
                .and_then(|id| state.get(id))
                .and_then(|t| self.key(t))
            {
                self.folded.remove(key);
            }
            return true;
        }
        changed
    }
    fn items(&self, state: &TabsState, now: f64) -> Vec<Item<TabId>> {
        // A projected group can span nonconsecutive tabs. Preserve first occurrence
        // and member order without rewriting the underlying session on a view change.
        if !self.automatic && state.tabs().iter().all(|t| t.repo_group_id.is_none()) {
            return state.display_items(now);
        }
        let mut buckets: Vec<Vec<TabBarLayoutTab<TabId>>> = Vec::new();
        let mut indexes = HashMap::new();
        for tab in state.tabs() {
            let group = self.key(tab);
            let index = group
                .map(|key| *indexes.entry(key).or_insert(buckets.len()))
                .unwrap_or(buckets.len());
            if index == buckets.len() {
                buckets.push(Vec::new());
            }
            buckets[index].push(TabBarLayoutTab::new(tab.id, group.map(str::to_owned), None));
        }
        let tabs: Vec<_> = buckets.into_iter().flatten().collect();
        tab_bar_layout::display_items(&tabs, &state.idle_ids(now))
    }
}
impl Workspace {
    pub(super) fn bar_items(&self, now: f64) -> Vec<Item<TabId>> {
        self.presentation.items(&self.state, now)
    }
    pub(super) fn bar_group(&self, id: TabId) -> Option<&str> {
        self.presentation.key(self.state.get(id)?)
    }
    pub(super) fn bar_members(&self, key: &str) -> Vec<TabId> {
        self.state
            .tabs()
            .iter()
            .filter(|t| self.presentation.key(t) == Some(key))
            .map(|t| t.id)
            .collect()
    }
    pub(super) fn detach_from_group(&mut self, id: TabId) {
        if self.presentation.automatic
            && let Some(key) = self.bar_group(id).map(str::to_owned)
        {
            self.presentation.exceptions.insert(id, key);
        }
        self.state.remove_from_repo_group(id);
    }
    pub(super) fn visible_numbers(&self, now: f64) -> Vec<TabId> {
        self.bar_items(now)
            .into_iter()
            .filter_map(|item| match item {
                Item::Tab(id) if !self.is_folded(id) => Some(id),
                _ => None,
            })
            .collect()
    }
    pub(super) fn is_folded(&self, id: TabId) -> bool {
        self.bar_group(id)
            .is_some_and(|g| self.presentation.folded.contains(g))
    }
    pub(super) fn fold_label(&self, key: &str) -> &'static str {
        if self.presentation.folded.contains(key) {
            "Expand Repository"
        } else {
            "Collapse Repository"
        }
    }
    pub(super) fn toggle_fold(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.presentation.folded.remove(key) {
            self.presentation.folded.insert(key.to_owned());
        }
        self.fold_changed(cx);
    }
    pub(super) fn fold_all(&mut self, fold: bool, cx: &mut Context<Self>) {
        self.presentation.folded.clear();
        if fold {
            self.presentation.folded = self
                .state
                .tabs()
                .iter()
                .filter_map(|t| self.presentation.key(t).map(str::to_owned))
                .collect();
        }
        self.fold_changed(cx);
    }
    fn fold_changed(&mut self, cx: &mut Context<Self>) {
        self.hover = None;
        self.drag = None;
        self.anims.reset();
        self.scroll_to_selected();
        cx.notify();
    }
    pub(super) fn sync_presentation(&mut self, cx: &mut Context<Self>) {
        let old = self.presentation.position;
        if self
            .presentation
            .sync(&self.state, &crate::settings::Settings::get(cx).tabs)
        {
            if old != self.presentation.position {
                self.scroll = Default::default();
                self.drag = None;
                self.anims.reset();
                self.hover = None;
                self.idle_open = false;
                *self.frames.borrow_mut() = Default::default();
            }
            self.scroll_to_selected();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chau7_next_core::tabs_state::TabColor;
    #[test]
    fn projecting_and_folding_preserve_session_order_and_selection() {
        let mut state = TabsState::new();
        for (id, root) in [(1, "/a/repo"), (2, "/b/repo"), (3, "/a/repo")] {
            let mut tab = TabMeta::new(id, TabColor::ALL[0]);
            tab.primary_git_root = Some(root.into());
            state.push(tab, id == 1);
        }
        let mut view = TabPresentation::default();
        let mut settings = TabsSettings {
            tab_bar_position: TabBarPosition::Left,
            ..Default::default()
        };
        view.sync(&state, &settings);
        let order = |v: &TabPresentation, s: &TabsState| {
            v.items(s, 0.)
                .into_iter()
                .filter_map(|i| {
                    if let Item::Tab(id) = i {
                        Some(id)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&view, &state), [1, 3, 2]);
        view.folded.insert("/a/repo".into());
        view.sync(&state, &settings);
        assert!(view.folded.contains("/a/repo"));
        assert_eq!(state.selected(), Some(1));
        state.select(3);
        view.sync(&state, &settings);
        assert!(view.folded.is_empty());
        settings.tab_bar_position = TabBarPosition::Top;
        view.sync(&state, &settings);
        assert_eq!(order(&view, &state), [1, 2, 3]);
        assert!(state.tabs().iter().all(|t| t.repo_group_id.is_none()));
    }
}
