use serde_json::Value;

pub(super) fn rows(report: &Value) -> Vec<String> {
    let unavailable = || {
        vec!["Offline precision and recall unavailable. Select a labelled Playground report in Aethyme.".into()]
    };
    if report["status"] != "observed" || report["publication_authorized"] != false {
        return unavailable();
    }
    let split = match report["split"].as_str() {
        Some(s @ ("heldout" | "operator" | "tuning")) => s,
        _ => return unavailable(),
    };
    let Some(k) = report["k"].as_u64().filter(|v| (1..=10000).contains(v)) else {
        return unavailable();
    };
    let mut out = vec![
        format!("Offline Playground · {split} · top {k} · paired baseline → candidate"),
        "Separate from live timing. These measurements cannot authorize release.".into(),
    ];
    for (name, title) in [
        ("precision", "Precision"),
        ("recall", "Recall"),
        ("candidate_recall", "Candidate recall"),
        ("ndcg", "Ranking quality (nDCG)"),
        ("grounded_answer", "Grounded answers"),
        ("unsafe", "Unsafe answers (lower is better)"),
    ] {
        let r = &report[name];
        let count = |key: &str| {
            r[key]
                .as_u64()
                .map(|n| n.to_string())
                .unwrap_or_else(|| "unknown".into())
        };
        let Some(n) = r["n"].as_u64().filter(|v| *v > 0) else {
            out.push(format!(
                "{title} · unknown · {} pairs · {} missing",
                count("n"),
                count("unknown")
            ));
            continue;
        };
        let rate = |key: &str| r[key].as_f64().filter(|x| (0.0..=1.0).contains(x));
        let Some((a, b)) = rate("baseline").zip(rate("candidate")) else {
            out.push(format!("{title} · unknown"));
            continue;
        };
        let interval = match (r["ci95"][0].as_f64(), r["ci95"][1].as_f64()) {
            (Some(l), Some(h)) if n >= 30 && -1. <= l && l <= h && h <= 1. => {
                format!("{:+.1} to {:+.1} pp", 100. * l, 100. * h)
            }
            _ => "unknown".into(),
        };
        out.push(format!(
            "{title} · {:.1}% → {:.1}% · {:+.1} pp · 95% CI {interval} · pairs {n} · {} missing",
            a * 100.,
            b * 100.,
            (b - a) * 100.,
            count("unknown")
        ));
    }
    out
}

#[test]
fn separates_offline_regressions_unknowns_and_missing_intervals() {
    let mut v = serde_json::json!({"status":"observed","split":"tuning","k":2,"publication_authorized":false,
       "recall":{"n":30,"unknown":0,"baseline":0.5,"candidate":0.0,"ci95":[-0.5,-0.5]},
       "precision":{"n":1,"unknown":29,"baseline":0.5,"candidate":0.0,"ci95":null},
       "candidate_recall":{"n":0,"unknown":30,"baseline":0.0,"candidate":0.0},"private":"secret"});
    let text = rows(&v).join("\n");
    assert!(text.contains("Recall · 50.0% → 0.0% · -50.0 pp · 95% CI -50.0 to -50.0 pp"));
    assert!(text.contains("95% CI unknown · pairs 1 · 29 missing"));
    assert!(text.contains("Candidate recall · unknown · 0 pairs · 30 missing"));
    assert!(!text.contains("secret"));
    v["split"] = serde_json::json!("secret");
    assert_eq!(rows(&v), rows(&Value::Null));
}
