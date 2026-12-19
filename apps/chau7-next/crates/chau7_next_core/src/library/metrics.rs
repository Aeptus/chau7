use serde_json::Value;

// Compare only named, mutually exclusive buckets. Missing sparse fields
// stay unknown. Keep unattended async CI time out of the wait totals.
pub(super) fn attribution(result: &Value) -> Vec<String> {
    let windows = ["baseline", "candidate"].map(|key| &result[key]);
    let counts = windows.map(|s| {
        s["attribution_samples"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "unknown".into())
    });
    let mut rows = vec![format!(
        "Attributed samples · {} baseline · {} candidate",
        counts[0], counts[1]
    )];
    for (name, label) in [
        ("broker_service", "Aethyme service"),
        ("child_process_wait", "Child process"),
        ("capacity_wait", "Host capacity"),
        ("lock_wait", "Locks"),
        ("git", "Git"),
        ("network_provider_wait", "Network or provider"),
        ("repository_setup", "Repository setup"),
        ("repository_dependency", "Dependencies"),
        ("hook_execution", "Hooks"),
        ("repository_test", "Repository tests"),
        ("ci_queue_wait", "CI queue wait"),
        ("ci_execution", "CI execution wait"),
        ("unknown", "Unattributed"),
    ] {
        let values = windows.map(|s| {
            let samples = s["attribution_samples"].as_u64()?;
            if samples == 0 {
                return None;
            }
            let ms = s["exclusive_wall_ms"][name].as_u64()?;
            Some(format!("{:.2} ms", ms as f64 / samples as f64))
        });
        if values.iter().all(Option::is_none) {
            continue;
        }
        rows.push(format!(
            "{} · {} → {} per attributed command",
            label,
            values[0].as_deref().unwrap_or("unknown"),
            values[1].as_deref().unwrap_or("unknown")
        ));
    }
    if rows.len() == 1 {
        rows.push("No comparable wall-time breakdown.".into());
    }
    rows
}

#[test]
fn separate_ci_delay_sparse_windows_and_non_bucket_labels() {
    let result = serde_json::json!({"baseline":{"attribution_samples":2,"exclusive_wall_ms":{"broker_service":12,"ci_queue_wait":0}},
        "candidate":{"attribution_samples":1,"exclusive_wall_ms":{"broker_service":6,"ci_queue_wait":500,"unknown":7,"private":10}}});
    let text = attribution(&result).join("\n");
    assert!(text.contains("6.00 ms → 6.00 ms"));
    assert!(text.contains("0.00 ms → 500.00 ms"));
    assert!(text.contains("unknown → 7.00 ms"));
    assert!(!text.contains("private"));
}
