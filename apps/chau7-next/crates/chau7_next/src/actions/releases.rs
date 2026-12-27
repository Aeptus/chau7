//! Manual, read-only stable release check. No downloads or automatic installs.
use super::{CheckUpdates, ReleaseNotes};
use gpui::{App, PromptLevel};

const RELEASES: &str = "https://github.com/Aeptus/chau7/releases";
fn version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.trim_start_matches('v').split('.');
    let result = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(result)
}
fn newer(current: &str, latest: &str) -> Option<bool> {
    let (base, preview) = current
        .split_once('-')
        .map_or((current, false), |(base, _)| (base, true));
    let current = version(base)?;
    let latest = version(latest)?;
    Some(latest > current || latest == current && preview)
}
fn latest_tag() -> Option<String> {
    let output = std::process::Command::new(if cfg!(target_os = "macos") {
        "/usr/bin/curl"
    } else {
        "curl"
    })
    .args([
        "-q",
        "--proto",
        "=https",
        "--connect-timeout",
        "5",
        "--max-time",
        "12",
        "--max-filesize",
        "1048576",
        "-fsS",
        "https://api.github.com/repos/Aeptus/chau7/releases/latest",
    ])
    .output()
    .ok()?;
    if !output.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    Some(json["tag_name"].as_str()?.to_owned())
}
pub fn register_releases(cx: &mut App) {
    cx.on_action(|_: &ReleaseNotes, cx| cx.open_url(RELEASES));
    cx.on_action(|_: &CheckUpdates, cx| {
        let Some(handle) = cx.active_window() else {
            cx.open_url(RELEASES);
            return;
        };
        let current = option_env!("CHAU7_CLI_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        let task = cx.background_executor().spawn(async { latest_tag() });
        cx.spawn(async move |cx| {
            let tag = task.await;
            let (title, details) = match tag.as_deref().and_then(|v| newer(current, v)) {
                Some(available) => (
                    if available {
                        "Update Available"
                    } else {
                        "Chau7 Is Up to Date"
                    },
                    format!(
                        "{}  {}\n{}  {}",
                        crate::l10n::tr("Installed"),
                        current,
                        crate::l10n::tr("Latest Release"),
                        tag.unwrap_or_default()
                    ),
                ),
                None => (
                    "Couldn’t Check for Updates",
                    crate::l10n::tr("Try again later or view releases on GitHub."),
                ),
            };
            let answer = cx.update(|cx| {
                handle.update(cx, |_, window, cx| {
                    crate::l10n::prompt(
                        window,
                        PromptLevel::Info,
                        title,
                        Some(&details),
                        &["OK", "Release Notes"],
                        cx,
                    )
                })
            });
            if let Ok(prompt) = answer
                && prompt.await.ok() == Some(1)
            {
                cx.update(|cx| cx.open_url(RELEASES));
            }
        })
        .detach();
    });
}
#[cfg(test)]
mod tests {
    #[test]
    fn compares_stable_versions() {
        for (current, tag, result) in [
            ("0.6.0-rc.3", "v0.6.0", Some(true)),
            ("0.6.0-rc.3", "v0.5.1", Some(false)),
            ("0.6.0", "0.6.0", Some(false)),
            ("0.9.9", "v0.10.0", Some(true)),
            ("0.6.0", "bad", None),
        ] {
            assert_eq!(super::newer(current, tag), result);
        }
    }
}
