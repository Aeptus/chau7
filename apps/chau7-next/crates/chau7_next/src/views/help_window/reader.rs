//! Reading room lives alongside bundled Help. Treat all returned content as text.
use super::*;
fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    chrome: Chrome,
) -> impl gpui::StatefulInteractiveElement + IntoElement + Styled {
    observed(crate::debug::ui::button(id, label, chrome))
}
use chau7_next_core::library::{Cancellation, Failure, Library, Page, Query};
mod delivery;
mod handoff;
#[cfg(all(feature = "native-parity-fixture", target_os = "macos"))]
mod native;
mod navigation;
mod operator;
mod persistence;
mod results;
#[cfg(all(feature = "native-parity-fixture", target_os = "macos"))]
pub(crate) use native::verify_native_fixture;

#[derive(Default)]
enum ReviewPreview {
    #[default]
    Empty,
    Rejected(&'static str),
    Ready(handoff::ReviewAction, String),
}

impl ReviewPreview {
    fn ready(&self) -> Option<(handoff::ReviewAction, &str)> {
        match self {
            Self::Ready(action, text) => Some((*action, text)),
            Self::Empty | Self::Rejected(_) => None,
        }
    }
}

#[test]
fn only_ready_previews_may_be_copied_or_delivered() {
    use handoff::ReviewAction::Summarize;
    assert_eq!(ReviewPreview::default().ready(), None);
    assert_eq!(ReviewPreview::Rejected("stale").ready(), None);
    let valid = ReviewPreview::Ready(Summarize, "verified".into());
    assert_eq!(valid.ready(), Some((Summarize, "verified")));
}

pub(super) struct ReadingRoom {
    client: Library,
    operator: operator::State,
    pending: Option<Cancellation>,
    page: Option<Page>,
    error: Option<Failure>,
    history: Vec<Query>,
    forward: Vec<Query>,
    bookmarks: Vec<Query>,
    state_path: Option<std::path::PathBuf>,
    storage_warning: Option<&'static str>,
    filter: Option<(String, String)>,
    review_selection: Vec<String>,
    review_preview: ReviewPreview,
    destination: Option<handoff::Target>,
    delivery_status: Option<String>,
}

impl Drop for ReadingRoom {
    fn drop(&mut self) {
        self.stop();
    }
}

impl ReadingRoom {
    pub(super) fn configured() -> Option<Self> {
        let client = Library::configured()?;
        let root = chau7_next_core::data_root::DataRoot::from_env();
        let state_path = persistence::path(root.config_dir(), client.repository_root());
        let (state_path, saved) = persistence::open(state_path);
        let storage_warning = state_path.is_none().then_some(
            "Saved data could not be read. Changes stay in this window. Reopen Help to retry.",
        );
        Some(Self {
            client,
            operator: Default::default(),
            pending: None,
            page: None,
            error: None,
            history: saved.history,
            forward: Vec::new(),
            bookmarks: saved.bookmarks,
            state_path,
            storage_warning,
            filter: None,
            review_selection: Vec::new(),
            review_preview: ReviewPreview::Empty,
            destination: None,
            delivery_status: None,
        })
    }

    fn save(&mut self, query: Query) {
        self.bookmarks.retain(|q| q != &query);
        if self.bookmarks.len() >= persistence::LIMIT {
            self.bookmarks.remove(0);
        }
        self.bookmarks.push(query);
        self.persist();
    }

    fn persist(&mut self) {
        let Some(path) = &self.state_path else { return };
        self.storage_warning = persistence::save(path, &self.bookmarks, &self.history)
            .err()
            .map(|_| "Could not save reading history and bookmarks to disk.");
    }

    fn clear_history(&mut self) {
        if let Some(path) = &self.state_path {
            if persistence::save(path, &self.bookmarks, &[]).is_err() {
                self.storage_warning = Some("Could not clear reading history. Try again.");
                return;
            }
            self.storage_warning = None;
        }
        // A page load resets the current page. Cancel it before its completion
        // can record the old query. A draft delivery keeps its page and may finish.
        if self.page.is_none() {
            self.stop();
        }
        self.history.clear();
        self.forward.clear();
    }

    fn clear_bookmarks(&mut self) {
        if let Some(path) = &self.state_path {
            if persistence::save(path, &[], &self.history).is_err() {
                self.storage_warning = Some("Could not clear bookmarks. Try again.");
                return;
            }
            self.storage_warning = None;
        }
        self.bookmarks.clear();
    }

    pub(super) fn stop(&mut self) {
        if let Some(active) = self.pending.take() {
            active.cancel();
        }
    }

    pub(super) fn reset(&mut self) {
        self.stop();
        self.operator.reset();
        self.page = None;
        self.error = None;
        self.filter = None;
        self.review_selection.clear();
        self.review_preview = ReviewPreview::Empty;
        self.destination = None;
        self.delivery_status = None;
    }
}

impl HelpView {
    fn load_page(&mut self, query: Query, cx: &mut Context<Self>) {
        self.load_page_with_history(query, true, cx);
    }

    fn load_page_with_history(&mut self, query: Query, record: bool, cx: &mut Context<Self>) {
        let Some(room) = self.room.as_mut() else {
            return;
        };
        room.reset();
        self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        let client = room.client.clone();
        let cancel = Cancellation::default();
        room.pending = Some(cancel.clone());
        let token = cancel.clone();
        let task = cx.background_spawn(async move { client.fetch(query, &token) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if cancel.stopped() {
                    return;
                }
                let Some(room) = this.room.as_mut() else {
                    return;
                };
                room.pending = None;
                match result {
                    Ok(mut page) => {
                        page.query.revision = Some(page.revision.clone());
                        if record && room.history.last() != Some(&page.query) {
                            room.forward.clear();
                            if room.history.len() >= persistence::LIMIT {
                                room.history.remove(0);
                            }
                            room.history.push(page.query.clone());
                        }
                        room.persist();
                        room.page = Some(page);
                    }
                    Err(error) => room.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
