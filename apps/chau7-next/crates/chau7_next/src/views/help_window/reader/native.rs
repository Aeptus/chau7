//! Reading-room acceptance in the actual native Help window.
//! Only the opt-in fixture runner can invoke this code.
use super::*;
use anyhow::{Context as _, Result, ensure};
use gpui::{AppContext, AsyncApp};
mod controls;
mod input;
use gpui_kit::test::TestWindowExt;
use input::{click, enter, settled};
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
        Ok::<_, anyhow::Error>((
            view.selected,
            room.state_path
                .clone()
                .context("missing writable reading state")?,
        ))
    })?;
    cx.update_window(window, |_, window, _| -> Result<()> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let raw =
            HasWindowHandle::window_handle(window).map_err(|e| anyhow::anyhow!(e.to_string()))?;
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
        let saved = persistence::load(&state_path)?;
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

    let mut correction_preview = false;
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
        if operation == "review" {
            correction_preview = controls::editor(window, &view, &related, cx).await?;
        }
        navigation.push(json!({"operation":operation,"items":related.items.len(),"elapsed_ms":related.elapsed_ms,"response_bytes":related.response_bytes}));
        click(window, "help-navigation", "library-back", cx).await?;
        page(window, &view, "search", cx).await?;
    }

    // Select actual result and render a review preview without writing to a tab.
    click(window, "help-content", "review-select-0", cx).await?;
    click(window, "help-content", "review-action-Summarize", cx).await?;
    let preview_bytes = cx.update(|cx| -> Result<usize> {
        let room = view.read(cx).room.as_ref().unwrap();
        let (action, preview) = room
            .review_preview
            .ready()
            .context("missing review preview")?;
        ensure!(
            action == handoff::ReviewAction::Summarize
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

    let experiment_stage = controls::experiment(window, &view, cx).await?;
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

    let persisted = persistence::load(&state_path)?;
    ensure!(
        !persisted.history.is_empty() && persisted.bookmarks == vec![target.clone()],
        "isolated reading state was not retained"
    );

    Ok(json!({
        "help_entry": "registered ShowHelp action",
        "native_window": "AppKit",
        "correction_preview_discarded":correction_preview,
        "experiment_stage":experiment_stage,
        "query_edit": "InputState.replace_all",
        "query_submit": "NSApplication.sendEvent Return",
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
        "appkit_keyboard_events": true
    }))
}
