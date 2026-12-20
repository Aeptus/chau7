//! Dispatch only to the isolated reading fixture window.
use super::*;
use gpui::{
    Focusable, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput, ScrollDelta,
    ScrollWheelEvent, TouchPhase, point,
};
pub(super) async fn settled(window: AnyWindowHandle, cx: &mut AsyncApp) -> Result<()> {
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

pub(super) async fn click(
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

pub(super) async fn enter(
    window: AnyWindowHandle,
    view: &Entity<HelpView>,
    text: &str,
    cx: &mut AsyncApp,
) -> Result<()> {
    // Changes use InputState's normal edit API with Change events enabled.
    // Submit through AppKit after releasing the GPUI borrow.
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
            search.read(cx).focus_handle(cx).is_focused(window),
            "native query input did not acquire focus"
        );
        ensure!(
            search.read(cx).value().as_str() == text,
            "native query input did not retain the requested text"
        );
        Ok(())
    })??;
    let native = crate::native_parity_fixture::owned_native_window(window, cx)
        .map_err(anyhow::Error::msg)?;
    let main = objc2::MainThreadMarker::new().context("Return needs the main thread")?;
    let application = objc2_app_kit::NSApplication::sharedApplication(main);
    crate::workspace::send_owned_key_event(
        &application,
        &native,
        "\r",
        objc2_app_kit::NSEventModifierFlags::empty(),
        36,
    )
    .map_err(anyhow::Error::msg)?;
    drop(native);
    drop(application);
    settled(window, cx).await
}
