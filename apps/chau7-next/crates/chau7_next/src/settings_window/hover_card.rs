//! Hover card (`HoverCardSettingsView.swift`): "Visible Sections", one
//! toggle per card row.

use gpui::{SharedString, div, prelude::*, px};

use super::SectionContext;
use super::update;
use super::widgets::section as titled;
use crate::settings::HoverCardSettings;

pub(super) fn section(ctx: &SectionContext) -> gpui::Div {
    let chrome = ctx.chrome;
    let current = &ctx.settings.hover_card;
    HoverCardSettings::FIELDS.iter().fold(
        titled("Hover Card: Visible Sections", chrome),
        |d, (key, label, get, set)| {
            let on = get(current);
            let set = *set;
            d.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .min_h(px(30.0))
                    .child(div().text_sm().text_color(chrome.text).child(*label))
                    .child(super::controls::toggle_with(
                        SharedString::from(*key),
                        on,
                        chrome,
                        move |cx, next| update(cx, move |s| set(&mut s.hover_card, next)),
                    )),
            )
        },
    )
}
