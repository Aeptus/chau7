//! Value-driven controls. The caller owns persistence and side effects.
use gpui::{SharedString, div, prelude::*, px};

use crate::theme::Chrome;

pub(super) fn switch_track(on: bool, chrome: Chrome) -> gpui::Div {
    div()
        .w(px(38.0))
        .h(px(22.0))
        .rounded_full()
        .p(px(2.0))
        .flex()
        .when(on, |d| d.justify_end())
        .bg(if on { chrome.accent } else { chrome.border })
        .child(div().size(px(18.0)).rounded_full().bg(gpui::white()))
}

pub(super) fn toggle_with(
    id: impl Into<gpui::ElementId>,
    on: bool,
    chrome: Chrome,
    on_change: impl Fn(&mut gpui::App, bool) + 'static,
) -> gpui::Stateful<gpui::Div> {
    switch_track(on, chrome)
        .id(id)
        .cursor_pointer()
        .on_click(move |_, _, cx| on_change(cx, !on))
}

pub(super) fn stepper(
    id: &'static str,
    value: String,
    chrome: Chrome,
    apply: impl Fn(&mut gpui::App, i32) + Copy + 'static,
) -> gpui::Div {
    let button = |suffix: &'static str, label: &'static str, delta: i32| {
        div()
            .id(SharedString::from(format!("{id}-{suffix}")))
            .size(px(24.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .bg(chrome.tab_bg)
            .hover(|d| d.bg(chrome.tab_hover_bg))
            .child(label)
            .on_click(move |_, _, cx| apply(cx, delta))
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(button("dec", "−", -1))
        .child(div().min_w(px(44.0)).text_center().text_sm().child(value))
        .child(button("inc", "+", 1))
}
