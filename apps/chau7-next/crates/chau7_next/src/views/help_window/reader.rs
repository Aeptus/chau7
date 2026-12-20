//! Reading room lives alongside bundled Help. Treat all returned content as text.
use super::*;
use crate::debug::ui::button;
use chau7_next_core::library::{Cancellation, Failure, Library, Page, Query};
mod navigation;
mod persistence;
mod results;

pub(super) struct ReadingRoom {
    client: Library,
    pending: Option<Cancellation>,
    page: Option<Page>,
    error: Option<Failure>,
    history: Vec<Query>,
    forward: Vec<Query>,
    bookmarks: Vec<Query>,
    state_path: std::path::PathBuf,
    filter: Option<(String, String)>,
}

impl Drop for ReadingRoom {
    fn drop(&mut self) {
        self.stop();
    }
}

impl ReadingRoom {
    pub(super) fn configured() -> Option<Self> {
        let state_path = persistence::path(&chau7_next_core::data_root::DataRoot::from_env());
        let saved = persistence::load(&state_path);
        Some(Self {
            client: Library::configured()?,
            pending: None,
            page: None,
            error: None,
            history: saved.history,
            forward: Vec::new(),
            bookmarks: saved.bookmarks,
            state_path,
            filter: None,
        })
    }

    fn save(&mut self, query: Query) {
        self.bookmarks.retain(|q| q != &query);
        if self.bookmarks.len() >= 24 {
            self.bookmarks.remove(0);
        }
        self.bookmarks.push(query);
        persistence::save(&self.state_path, &self.bookmarks, &self.history);
    }

    pub(super) fn stop(&mut self) {
        if let Some(active) = self.pending.take() {
            active.cancel();
        }
    }

    pub(super) fn reset(&mut self) {
        self.stop();
        self.page = None;
        self.error = None;
        self.filter = None;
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
                    Ok(page) => {
                        let mut saved = page.query.clone();
                        saved.revision = Some(page.revision.clone());
                        if record && room.history.last() != Some(&saved) {
                            room.forward.clear();
                            if room.history.len() >= 24 {
                                room.history.remove(0);
                            }
                            room.history.push(saved);
                        }
                        persistence::save(&room.state_path, &room.bookmarks, &room.history);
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
