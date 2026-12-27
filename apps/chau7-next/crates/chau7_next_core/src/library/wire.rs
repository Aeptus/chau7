use super::*;
pub(super) fn validate(v: &Value) -> Result<(), Failure> {
    if v["schema_version"] != 1 {
        return Err(Failure::Incompatible);
    }
    match (v["ok"].as_bool(), v["status"].as_str()) {
        (Some(true), Some("ok" | "partial")) => Ok(()),
        (Some(false), Some("stale")) => Err(Failure::Stale),
        (Some(false), Some("cancelled")) => Err(Failure::Cancelled),
        (Some(false), Some("denied")) => Err(Failure::Denied),
        (Some(false), Some("unavailable")) => Err(Failure::Unavailable),
        (Some(false), Some("invalid")) => Err(Failure::Invalid),
        _ => Err(Failure::Incompatible),
    }
}

pub(super) fn negotiate(caps: &Value, q: &Query) -> Result<String, Failure> {
    validate(caps)?;
    let result = &caps["result"];
    let methods = &result["input_schema"]["properties"]["operation"]["enum"];
    if result["server"] != "aethyme-knowledge"
        || result["write_authorized"] != false
        || result["collections"] != json!(["public"])
        || !methods
            .as_array()
            .is_some_and(|ops| ops.iter().any(|op| op == q.operation))
    {
        return Err(Failure::Incompatible);
    }
    let rev = caps["revision"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
        .ok_or(Failure::Incompatible)?;
    if q.revision.as_deref().is_some_and(|r| r != rev) {
        return Err(Failure::Stale);
    }
    Ok(rev.into())
}

pub(super) fn decode(mut v: Value, query: Query, revision: String) -> Result<Page, Failure> {
    validate(&v)?;
    if v["revision"] != revision {
        return Err(Failure::Stale);
    }
    let result = v
        .get_mut("result")
        .filter(|r| r.is_object())
        .ok_or(Failure::Incompatible)?;
    let panel = matches!(query.operation, "telemetry" | "health");
    let (items, end): (Vec<Citation>, _) = if panel {
        (Vec::new(), query.cursor)
    } else {
        let citations = result
            .get_mut("citations")
            .ok_or(Failure::Incompatible)?
            .take();
        let count = citations.as_array().ok_or(Failure::Incompatible)?.len();
        let end = query.cursor.checked_add(count).ok_or(Failure::TooLarge)?;
        if count > 6 || end > 32 {
            return Err(Failure::TooLarge);
        }
        let items = serde_json::from_value(citations).map_err(|_| Failure::Incompatible)?;
        (items, end)
    };
    let diagnostics = summary(query.operation, result);
    let next = match v.get("next_cursor") {
        Some(Value::Null) => None,
        Some(n) if !items.is_empty() && end < 32 && n.as_u64() == Some(end as u64) => Some(end),
        _ => return Err(Failure::Incompatible),
    };
    Ok(Page {
        query,
        revision,
        next,
        partial: v["status"] == "partial",
        items,
        diagnostics,
        elapsed_ms: 0,
        response_bytes: 0,
    })
}

fn summary(op: &str, result: &Value) -> Vec<String> {
    let number = |v: &Value| {
        v.as_number()
            .map(ToString::to_string)
            .unwrap_or_else(|| "unknown".into())
    };
    match op {
        "telemetry" => {
            let mut rows = Vec::new();
            for key in ["baseline", "candidate"] {
                let s = &result[key];
                rows.push(format!(
                    "{key} · {} samples · mean {} ms · coverage {} · unknown {}",
                    number(&s["samples"]),
                    number(&s["mean_ms"]),
                    number(&s["coverage"]),
                    number(&s["unknown"])
                ));
            }
            rows.push(format!("Difference · {} ms", number(&result["delta_ms"])));
            if result["log_status"] != "observed" {
                rows.push("Timing history unavailable or empty.".into());
            }
            for key in ["baseline", "candidate"] {
                let s = &result[key];
                rows.push(format!(
                    "{key} · engine {} samples, mean {} ms · wall coverage {} · unattributed {} ms",
                    number(&s["engine_samples"]),
                    number(&s["engine_mean_ms"]),
                    number(&s["wall_time_coverage"]),
                    number(&s["unknown_ms"])
                ));
            }
            rows.extend(super::quality::rows(&result["offline_quality"]));
            rows.extend(super::metrics::attribution(result));
            rows
        }
        "health" => [
            "samples", "current", "archived", "unknown", "disputed", "coverage",
        ]
        .into_iter()
        .map(|k| format!("{k} · {}", number(&result[k])))
        .collect(),
        _ => {
            let mut rows = Vec::new();
            if op == "review" {
                rows.push(
                    "Review preview only. Opening a record leaves the original unchanged.".into(),
                );
            }
            let trust = &result["trust_policy"];
            if trust["safe_to_use_as_answer"] != true || trust["degraded"] == true {
                rows.push(
                    "Navigation only. Verify freshness and applicability against the source."
                        .into(),
                );
                if let Some(reason) = trust["reason"].as_str().filter(|v| !v.is_empty()) {
                    rows.push(reason.chars().take(320).collect());
                }
            }
            rows
        }
    }
}
