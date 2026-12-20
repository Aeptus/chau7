//! Reading-room acceptance in the actual native Help window.
//! Only the opt-in fixture runner can invoke this code.
use super::*;
use anyhow::{Context as _, Result, ensure};
use gpui::{
    AppContext, AsyncApp, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, PlatformInput, ScrollDelta, ScrollWheelEvent, TouchPhase, point,
};
use gpui_kit::test::TestWindowExt;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub(crate) async fn verify_native_fixture(cx: &mut AsyncApp) -> Result<Value, String> {
    verify(cx).await.map_err(|error| format!("{error:#}"))
}

async fn frame(window: AnyWindowHandle, cx: &mut AsyncApp) -> Result<()> {
    crate::native_parity_fixture::next_frame(window, cx)
        .await
        .map_err(anyhow::Error::msg)?;
    Ok(())
}

async fn settled(window: AnyWindowHandle, cx: &mut AsyncApp) -> Result<()> {
    for _ in 0..2 {
        frame(window, cx).await?;
    }
    Ok(())
}

fn observed_bounds(window: &Window, id: &str) -> Result<gpui::Bounds<gpui::Pixels>> {
    window
        .try_find(SharedString::from(id.to_owned()))
        .map(|element| element.bounds())
        .with_context(|| format!("rendered element missing: {id}"))
}

async fn click(
    window: AnyWindowHandle,
    container: &str,
    id: &str,
    cx: &mut AsyncApp,
) -> Result<()> {
    // Use real measured bounds and scroll events to reveal offscreen controls.
    // The test observes the last completed native frame, never draws manually.
    let mut position = None;
    for _ in 0..4 {
        position = cx.update_window(window, |_, window, cx| -> Result<_> {
            let viewport = observed_bounds(window, container)?;
            let target = observed_bounds(window, id)?;
            let visible = window
                .try_find(SharedString::from(id.to_owned()))
                .is_some_and(|element| element.visible());
            let left = target.left().max(viewport.left());
            let right = target.right().min(viewport.right());
            let top = target.top().max(viewport.top());
            let bottom = target.bottom().min(viewport.bottom());
            if visible && left < right && top < bottom {
                return Ok(Some(point(
                    left + (right - left) * 0.5,
                    top + (bottom - top) * 0.5,
                )));
            }
            window.dispatch_event(
                PlatformInput::ScrollWheel(ScrollWheelEvent {
                    position: viewport.center(),
                    delta: ScrollDelta::Pixels(point(
                        px(0.),
                        viewport.center().y - target.center().y,
                    )),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                }),
                cx,
            );
            Ok(None)
        })??;
        if position.is_some() {
            break;
        }
        settled(window, cx).await?;
    }
    let position = position.with_context(|| format!("control is outside native viewport: {id}"))?;
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
            }),
            cx,
        );
    })?;
    settled(window, cx).await
}

async fn enter(
    window: AnyWindowHandle,
    view: &Entity<HelpView>,
    text: &str,
    cx: &mut AsyncApp,
) -> Result<()> {
    // Changes use InputState's normal edit API with Change events enabled.
    // Submission is a real GPUI KeyDown dispatched into the focused input.
    let search = cx.update(|cx| view.read(cx).search.clone());
    cx.update_window(window, |_, window, cx| {
        search.update(cx, |input, cx| {
            input.replace_all(text.to_owned(), window, cx);
            input.focus(window, cx);
        });
    })?;
    settled(window, cx).await?;
    cx.update_window(window, |_, window, cx| -> Result<()> {
        ensure!(
            search.read(cx).focus_handle().is_focused(window),
            "native query input did not acquire focus"
        );
        ensure!(
            search.read(cx).value().as_str() == text,
            "native query input did not retain the requested text"
        );
        window.dispatch_event(
            PlatformInput::KeyDown(KeyDownEvent {
                keystroke: Keystroke::parse("enter")?,
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
        Ok(())
    })??;
    settled(window, cx).await
}

async fn page(
    window: AnyWindowHandle,
    view: &Entity<HelpView>,
    operation: &str,
    cx: &mut AsyncApp,
) -> Result<Page> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let (pending, page, error) = cx.update(|cx| {
            let room = view
                .read(cx)
                .room
                .as_ref()
                .expect("configured Reading Room");
            (
                room.pending.is_some(),
                room.page.clone(),
                room.error.clone(),
            )
        });
        ensure!(error.is_none(), "loading {operation} failed: {error:?}");
        if !pending && let Some(page) = page {
            ensure!(
                page.query.operation == operation,
                "expected {operation} but observed {}",
                page.query.operation
            );
            ensure!(
                page.query.revision.as_deref() == Some(page.revision.as_str()),
                "the rendered page did not keep its revision pin"
            );
            settled(window, cx).await?;
            cx.update_window(window, |_, window, _| -> Result<()> {
                ensure!(
                    window
                        .try_find("library-page-header")
                        .is_some_and(|element| element.visible()),
                    "result heading was absent from the native viewport"
                );
                Ok(())
            })??;
            return Ok(page);
        }
        ensure!(
            Instant::now() < deadline,
            "timed out waiting for {operation}"
        );
        cx.background_executor()
            .timer(Duration::from_millis(25))
            .await;
        frame(window, cx).await?;
    }
}

async fn verify(cx: &mut AsyncApp) -> Result<Value> {
    ensure!(
        chau7_next_core::data_root::is_isolated_test_mode(),
        "native reading room requires an isolated profile"
    );
    let (window, view) = cx.update(|cx| {
        // Registered Help menu action opens the same window as in production.
        cx.dispatch_action(&crate::actions::ShowHelp);
        cx.activate(true);
        cx.global::<ViewsState>()
            .help
            .as_ref()
            .map(|help| (help.window, help.view.clone()))
            .context("ShowHelp action did not open the native Help window")
    })?;
    settled(window, cx).await?;

    let (topic, state_path) = cx.update(|cx| {
        let view = view.read(cx);
        let room = view
            .room
            .as_ref()
            .context("Reading Room is not configured in the fixture")?;
        ensure!(
            room.history.is_empty() && room.bookmarks.is_empty(),
            "fixture started with existing reading history"
        );
        Ok::<_, anyhow::Error>((view.selected, room.state_path.clone()))
    })?;
    cx.update_window(window, |_, window, _| -> Result<()> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let raw = HasWindowHandle::window_handle(window)?;
        ensure!(
            matches!(raw.as_raw(), RawWindowHandle::AppKit(_)),
            "Help is not in an AppKit window"
        );
        for id in ["help-search", "help-content", "help-navigation"] {
            ensure!(
                window.try_find(id).is_some_and(|element| element.visible()),
                "{id} not visible in native Help"
            );
        }
        Ok(())
    })??;

    let term = std::env::var("CHAU7_NATIVE_READING_QUERY").unwrap_or_else(|_| "viewport".into());
    enter(window, &view, &term, cx).await?;
    let search = page(window, &view, "search", cx).await?;
    ensure!(
        !search.items.is_empty(),
        "the real catalogue returned no results for {term}"
    );
    let target = search
        .selection(1, "read")
        .context("first result has no readable revision-bound ID")?;

    // Save and open using the rendered result controls and native pointer path.
    click(window, "help-content", "library-save-0", cx).await?;
    cx.update(|cx| -> Result<()> {
        let room = view.read(cx).room.as_ref().unwrap();
        ensure!(
            room.bookmarks == vec![target.clone()],
            "Save did not store the pinned selection"
        );
        let saved = persistence::load(&room.state_path);
        ensure!(
            saved.bookmarks == room.bookmarks,
            "bookmark was not persisted in the isolated profile"
        );
        Ok(())
    })?;
    click(window, "help-content", "library-read-0", cx).await?;
    let opened = page(window, &view, "read", cx).await?;
    ensure!(
        opened.query == target && !opened.items.is_empty(),
        "Open did not display the pinned first record"
    );

    click(window, "help-navigation", "library-back", cx).await?;
    let back = page(window, &view, "search", cx).await?;
    ensure!(
        back.query == search.query,
        "Back did not restore the search revision"
    );
    click(window, "help-navigation", "library-forward", cx).await?;
    let forward = page(window, &view, "read", cx).await?;
    ensure!(
        forward.query == opened.query,
        "Forward did not restore the opened record"
    );
    click(window, "help-navigation", "library-back", cx).await?;
    page(window, &view, "search", cx).await?;

    let mut navigation = Vec::new();
    for operation in ["context", "explain", "neighborhood", "impact", "review"] {
        click(
            window,
            "help-content",
            &format!("library-{operation}-0"),
            cx,
        )
        .await?;
        let related = page(window, &view, operation, cx).await?;
        ensure!(
            related.query.text == target.text && related.revision == search.revision,
            "{operation} lost its pinned first result"
        );
        navigation.push(json!({"operation":operation,"items":related.items.len(),"elapsed_ms":related.elapsed_ms,"response_bytes":related.response_bytes}));
        click(window, "help-navigation", "library-back", cx).await?;
        page(window, &view, "search", cx).await?;
    }

    // Select actual result and render a review preview without writing to a tab.
    click(window, "help-content", "review-select-0", cx).await?;
    click(window, "help-content", "review-action-Summarize", cx).await?;
    let preview_bytes = cx.update(|cx| -> Result<usize> {
        let room = view.read(cx).room.as_ref().unwrap();
        let preview = room
            .review_preview
            .as_ref()
            .context("missing review preview")?;
        ensure!(
            room.review_action == Some(handoff::ReviewAction::Summarize)
                && room.review_selection == vec![target.text.clone()]
                && preview.contains(&target.text)
                && preview.contains(&search.revision),
            "review preview lost its selected citation or page revision"
        );
        ensure!(
            room.destination.is_none(),
            "preview selected a destination without user confirmation"
        );
        Ok(preview.len())
    })?;

    click(window, "help-navigation", "library-saved", cx).await?;
    let saved = page(window, &view, "read", cx).await?;
    ensure!(
        saved.query == target,
        "Saved did not reopen the pinned record"
    );

    // An invalid visible result number must surface the reader's actual error.
    enter(window, &view, "open 999999", cx).await?;
    cx.update(|cx| -> Result<()> {
        let room = view.read(cx).room.as_ref().unwrap();
        ensure!(
            room.error == Some(Failure::Invalid) && room.page.is_none() && room.pending.is_none(),
            "invalid result selection failed to enter recoverable error state"
        );
        Ok(())
    })?;
    cx.update_window(window, |_, window, _| -> Result<()> {
        ensure!(
            window
                .try_find("library-error")
                .is_some_and(|element| element.visible()),
            "input error was not rendered in the actual Help viewport"
        );
        Ok(())
    })??;
    click(window, "help-navigation", "library-cancel", cx).await?;
    cx.update(|cx| -> Result<()> {
        let view = view.read(cx);
        let room = view.room.as_ref().unwrap();
        ensure!(
            room.error.is_none() && room.page.is_none() && view.selected == topic,
            "Close did not restore the bundled Help topic"
        );
        Ok(())
    })?;
    cx.update_window(window, |_, window, _| -> Result<()> {
        ensure!(
            window.try_find("library-error").is_none()
                && window.try_find("library-page-header").is_none(),
            "library error or result remained in bundled Help"
        );
        Ok(())
    })??;

    let persisted = persistence::load(&state_path);
    ensure!(
        !persisted.history.is_empty() && persisted.bookmarks == vec![target.clone()],
        "isolated reading state was not retained"
    );

    Ok(json!({
        "help_entry": "registered ShowHelp action",
        "native_window": "AppKit",
        "query_edit": "InputState.replace_all",
        "query_submit": "GPUI PlatformInput::KeyDown enter",
        "navigation_dispatch": "GPUI PlatformInput mouse and wheel events",
        "rendered_viewports_checked": true,
        "query": term,
        "catalogue_revision": search.revision,
        "search_items": search.items.len(),
        "opened_record": target.text,
        "opened_items": opened.items.len(),
        "back_forward": true,
        "bookmarks_persisted": persisted.bookmarks.len(),
        "history_persisted": persisted.history.len(),
        "navigation": navigation,
        "review_preview_bytes": preview_bytes,
        "error_rendered": "invalid result number",
        "bundled_help_recovered": true,
        "direct_handler_calls": false,
        "appkit_keyboard_events": false
    }))
}
