//! Exercise previews only. No native fixture action can commit a proposal or start a run.
use super::*;

async fn response(
    window: AnyWindowHandle,
    view: &Entity<HelpView>,
    cx: &mut AsyncApp,
) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(result) = cx.update(|cx| {
            view.read(cx)
                .room
                .as_ref()
                .unwrap()
                .operator
                .fixture_response()
        }) {
            settled(window, cx).await?;
            return result.map_err(anyhow::Error::msg);
        }
        ensure!(Instant::now() < deadline, "operator request did not settle");
        cx.background_executor()
            .timer(Duration::from_millis(30))
            .await;
        frame(window, cx).await?;
    }
}

pub(super) async fn editor(
    window: AnyWindowHandle,
    view: &Entity<HelpView>,
    page: &Page,
    cx: &mut AsyncApp,
) -> Result<bool> {
    if !cx.update(|cx| view.read(cx).room.as_ref().unwrap().client.editor_enabled()) {
        return Ok(false);
    }
    click(window, "help-content", "library-control-inspect", cx).await?;
    let info = response(window, view, cx).await?;
    ensure!(
        info["revision"] == page.revision && info["result"]["id"] == page.query.text,
        "incorrect editor target"
    );
    click(window, "help-content", "library-control-correct", cx).await?;
    let (reason, body) = cx
        .update(|cx| {
            view.read(cx)
                .room
                .as_ref()
                .unwrap()
                .operator
                .fixture_inputs()
        })
        .context("correction form absent")?;
    cx.update_window(window, |_, window, cx| {
        reason.update(cx, |field, cx| {
            field.replace_all("Native preview only", window, cx)
        });
        body.update(cx, |field, cx| {
            field.replace_all("Isolated correction sample", window, cx)
        });
    })?;
    settled(window, cx).await?;
    click(window, "help-content", "library-control-preview", cx).await?;
    let preview = response(window, view, cx).await?;
    let result = &preview["result"];
    ensure!(
        preview["revision"] == page.revision
            && result["preview"] == true
            && result["before"] == info["result"]["body"]
            && result["after"] == "Isolated correction sample"
            && result["publication_authorized"] == false
            && result["confirmation"]["request"] == page.query.text,
        "invalid correction preview"
    );
    click(window, "help-content", "library-control-discard", cx).await?;
    ensure!(
        response(window, view, cx).await?.is_null(),
        "discard retained the confirmation"
    );
    Ok(true)
}

pub(super) async fn experiment(
    window: AnyWindowHandle,
    view: &Entity<HelpView>,
    cx: &mut AsyncApp,
) -> Result<Option<String>> {
    if !cx.update(|cx| {
        view.read(cx)
            .room
            .as_ref()
            .unwrap()
            .client
            .experiment_enabled()
    }) {
        return Ok(None);
    }
    click(window, "help-navigation", "library-telemetry", cx).await?;
    page(window, view, "telemetry", cx).await?;
    click(window, "help-content", "library-control-inspect", cx).await?;
    let state = response(window, view, cx).await?;
    let stage = state["status"].as_str().context("missing ledger stage")?;
    ensure!(
        state["revision"].is_string()
            && matches!(
                stage,
                "ready"
                    | "planned"
                    | "baseline"
                    | "run"
                    | "compare"
                    | "verified"
                    | "reverted"
                    | "paused"
            ),
        "experiment inspection failed"
    );
    Ok(Some(stage.to_owned()))
}
