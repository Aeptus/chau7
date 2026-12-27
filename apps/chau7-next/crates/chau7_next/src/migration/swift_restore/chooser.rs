//! First launch on macOS. Only fixed labels and numeric summaries reach the dialog.
#[cfg(target_os = "macos")]
use super::publish;
use super::{
    DataRoot, Options, Prepared, Result, has_target_state, prepare_next, swift_restore_import,
    swift_source,
};

pub(super) fn prepare(root: &DataRoot, options: Options) -> Result<Prepared> {
    if has_target_state(root)? {
        return Err("Destination already has restore data; nothing was overwritten".into());
    }
    let plan = if options.source == "swift" {
        Prepared::Swift(
            swift_restore_import::prepare_swift_import(&swift_source(&options.home))
                .map_err(|e| e.to_string())?
                .ok_or("Swift source contains no saved windows")?,
        )
    } else {
        let source = DataRoot::next_restore_source(options.home);
        if source.state_dir() == root.state_dir() {
            return Err("Source and destination profiles must differ".into());
        }
        Prepared::Next(prepare_next(&source)?.ok_or("Next source contains no saved windows")?)
    };
    plan.validate()?;
    Ok(plan)
}

#[cfg(target_os = "macos")]
fn dialog(script: &str, message: &str) -> Result<String> {
    let output = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", script, "--", message])
        .output()
        .map_err(|_| "Cannot open the Chau7 import dialog")?;
    if !output.status.success() {
        return Err("Import cancelled or dialog unavailable".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(target_os = "macos")]
pub(crate) fn choose(root: &DataRoot) -> Result<()> {
    if chau7_next_core::data_root::is_isolated_test_mode() {
        return Err("Use the explicit restore import command in isolated mode".into());
    }
    let choice = dialog(
        r#"on run argv
return button returned of (display dialog (item 1 of argv) with title "Chau7" buttons {"Cancel", "Development profile", "Earlier release"} default button "Cancel" cancel button "Cancel")
end run"#,
        "Choose a saved workspace to preview. Use Earlier release for Chau7 0.5.1. Close the old app and keep a backup first. Running jobs cannot transfer.",
    )?;
    let source = match choice.as_str() {
        "Earlier release" => "swift",
        "Development profile" => "next",
        _ => return Err("No workspace selected".into()),
    };
    let plan = prepare(
        root,
        Options {
            source: source.into(),
            home: root.home().to_owned(),
            dry_run: true,
        },
    )?;
    let report = plan.report(true);
    let warnings = report["warnings"]
        .as_object()
        .ok_or("Missing import warnings")?;
    if warnings.values().any(|count| count.as_u64() != Some(0)) {
        return Err("Some saved data cannot be transferred. Review the command-line dry run before importing.".into());
    }
    let summary = format!(
        "{}\n\n{} windows, {} tabs, {} panes. {} saved AI identities will remain inactive.\n\nCopy this workspace into Chau7? The original profile will stay in place.",
        choice,
        report["windows"],
        report["tabs"],
        report["panes"],
        report["preserved"]["inert_ai_identities"]
    );
    let answer = dialog(
        r#"on run argv
return button returned of (display dialog (item 1 of argv) with title "Review Chau7 import" buttons {"Cancel", "Import"} default button "Cancel" cancel button "Cancel")
end run"#,
        &summary,
    )?;
    if answer != "Import" {
        return Err("Import cancelled".into());
    }
    publish(root, &plan)
}

pub(crate) fn first_launch(root: &DataRoot) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let result = choose(root);
        if let Err(error) = &result
            && !chau7_next_core::data_root::is_isolated_test_mode()
            && !error.starts_with("Import cancelled")
        {
            let _ = dialog(
                r#"on run argv
display alert "Chau7 could not complete the import" message (item 1 of argv)
end run"#,
                error,
            );
        }
        result
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = root;
        Err("Select a saved profile with --import-chau7-restoration and --source-home".into())
    }
}
