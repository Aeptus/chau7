use super::*;
fn query() -> Query {
    Query {
        operation: "search",
        text: "viewport".into(),
        revision: Some("r".into()),
        cursor: 0,
    }
}
fn response() -> Value {
    json!({"schema_version":1,"ok":true,"status":"partial","revision":"r","next_cursor":1,
    "result":{"citations":[{"id":"id","title":"viewport","path":"docs/a","revision":"r","kind":"decision","status":"archived","excerpt":"<script>untrusted</script>"}]}})
}
#[test]
fn rejects_stale_responses_and_cursors() {
    let mut reply = response();
    let page = wire::decode(reply.clone(), query(), "r".into()).unwrap();
    assert!(page.partial);
    assert_eq!(page.items[0].status, "archived");
    assert_eq!(page.items[0].excerpt, "<script>untrusted</script>");
    assert_eq!(
        wire::decode(reply.clone(), query(), "other".into()).unwrap_err(),
        Failure::Stale
    );
    for cursor in [0, 2, 32] {
        reply["next_cursor"] = json!(cursor);
        assert_eq!(
            wire::decode(reply.clone(), query(), "r".into()).unwrap_err(),
            Failure::Incompatible
        );
    }
}
#[test]
fn bounds_pages_before_converting_citations() {
    let mut reply = response();
    reply["result"]["citations"] = json!([null, null, null, null, null, null, null]);
    assert_eq!(
        wire::decode(reply, query(), "r".into()).unwrap_err(),
        Failure::TooLarge
    );
    let mut reply = response();
    reply["next_cursor"] = Value::Null;
    let last = Query {
        cursor: 31,
        ..query()
    };
    assert!(
        wire::decode(reply.clone(), last, "r".into())
            .unwrap()
            .next
            .is_none()
    );
    for cursor in [32, usize::MAX] {
        let q = Query { cursor, ..query() };
        assert_eq!(
            wire::decode(reply.clone(), q, "r".into()).unwrap_err(),
            Failure::TooLarge
        );
    }
    reply["result"]["citations"] = Value::Null;
    assert_eq!(
        wire::decode(reply, query(), "r".into()).unwrap_err(),
        Failure::Incompatible
    );
}

#[test]
fn negotiate_only_supported_reads() {
    let mut caps = json!({"ok":true,"schema_version":1,"status":"ok","revision":"r","result":{"server":"aethyme-knowledge","write_authorized":false,"collections":["public"],"input_schema":{"properties":{"operation":{"enum":["search"]}}}}});
    assert_eq!(wire::negotiate(&caps, &query()).unwrap(), "r");
    caps["result"]["write_authorized"] = json!(true);
    assert_eq!(wire::negotiate(&caps, &query()), Err(Failure::Incompatible));
    caps["result"]["write_authorized"] = json!(false);
    caps["result"]["collections"] = json!(["public", "other"]);
    assert_eq!(wire::negotiate(&caps, &query()), Err(Failure::Incompatible));
    caps["result"]["collections"] = json!(["public"]);
    caps["revision"] = json!("new");
    assert_eq!(wire::negotiate(&caps, &query()), Err(Failure::Stale));
    caps["revision"] = json!("r\nother");
    assert_eq!(wire::negotiate(&caps, &query()), Err(Failure::Incompatible));
    caps["revision"] = json!("r");
    caps["schema_version"] = json!(2);
    assert_eq!(wire::negotiate(&caps, &query()), Err(Failure::Incompatible));
}
#[test]
fn missing_is_never_zero() {
    let q = Query {
        operation: "telemetry",
        ..query()
    };
    let value = json!({"schema_version":1,"ok":true,"status":"ok","next_cursor":null,"revision":"r","result":{"baseline":{"samples":0},"delta_ms":null}});
    let rows = wire::decode(value, q, "r".into()).unwrap().diagnostics;
    assert!(rows[0].contains("0 samples"));
    assert!(rows[1].contains("unknown samples"));
    assert!(rows[2].contains("unknown ms"));
}
#[test]
fn cancellation_and_unavailable_are_distinct() {
    let c = Cancellation::default();
    let client = Library {
        binary: "/missing/absent".into(),
        root: "/".into(),
        session: Default::default(),
    };
    assert_eq!(client.fetch(query(), &c).unwrap_err(), Failure::Unavailable);
    c.cancel();
    assert_eq!(client.fetch(query(), &c).unwrap_err(), Failure::Cancelled);
    assert_eq!(
        wire::validate(&json!({"schema_version":1,"ok":false,"status":"denied"})),
        Err(Failure::Denied)
    );
}

#[test]
fn keyboard_actions_keep_the_displayed_pin_and_respect_filters() {
    let mut value = response();
    value["result"]["citations"][0]["edition"] = json!("swift");
    let page = wire::decode(value, query(), "r".into()).unwrap();
    for (command, operation) in [
        ("open", "read"),
        ("save", "read"),
        ("impact", "impact"),
        ("why", "explain"),
        ("review", "review"),
        ("related", "neighborhood"),
        ("list", "context"),
    ] {
        let q = Query::for_input(&format!("{command} 1"), Some(&page), None).unwrap();
        assert_eq!(q.operation, operation);
        assert_eq!(q.text, "id");
        assert_eq!(q.revision.as_deref(), Some("r"));
        assert_eq!(q.cursor, 0);
    }
    let hidden = ("Edition".into(), "rust".into());
    assert_eq!(
        Query::for_input("open 1", Some(&page), Some(&hidden)),
        Err(Failure::Invalid)
    );
    for input in [
        "open 0",
        "save 7",
        "open 999999999999999999999999",
        "aethyme://public/r/../path",
        "aethyme://private/r/id",
    ] {
        assert_eq!(
            Query::for_input(input, Some(&page), None),
            Err(Failure::Invalid)
        );
    }
    assert_eq!(
        Query::for_input("open 1", None, None),
        Err(Failure::Invalid)
    );
    assert_eq!(
        Query::for_input("aethyme://public/r/id", None, None).unwrap(),
        page.selection(1, "read").unwrap()
    );
    assert_eq!(
        Query::for_input("open source", None, None)
            .unwrap()
            .operation,
        "search"
    );
}

#[test]
fn native_passages_are_cited_without_creating_broken_links() {
    let mut value = response();
    let item = &mut value["result"]["citations"][0];
    item["id"] = json!("");
    item["origin"] = json!("native");
    item["start_line"] = json!(2);
    item["end_line"] = json!(12);
    item["domain"] = json!("quality/".repeat(900));
    value["result"]["trust_policy"] = json!({"degraded":true,"reason":"Verify snapshot"});
    let page = wire::decode(value, query(), "r".into()).unwrap();
    assert!(page.selection(1, "read").is_none());
    assert!(
        page.items[0]
            .source_label()
            .contains("native · docs/a:2-12")
    );
    assert_eq!(page.items[0].facets().len(), 9);
    assert!(page.diagnostics.iter().any(|d| d == "Verify snapshot"));
    assert!(page.diagnostics[0].contains("Navigation only"));
}

#[test]
#[ignore = "requires an explicitly configured read-only Aethyme Playground and a public search term"]
fn public_reading_sequence() {
    let client = Library::configured().expect("configure the Playground reader");
    let term = std::env::var("CHAU7_PLAYGROUND_QUERY").expect("public search term");
    let token = Cancellation::default();
    let query = Query::for_input(&term, None, None).unwrap();
    assert_eq!(query.operation, "search");
    let page = client.fetch(query, &token).unwrap();
    let id = &page
        .items
        .first()
        .expect("expected a declared public hit")
        .id;
    let link = format!("aethyme://public/{}/{id}", page.revision);
    let linked = Query::from_public_link(&link).unwrap();
    assert_eq!(
        linked,
        Query::for_input("open 1", Some(&page), None).unwrap()
    );
    for command in [
        "open 1",
        "list 1",
        "why 1",
        "related 1",
        "impact 1",
        "review 1",
    ] {
        let q = Query::for_input(command, Some(&page), None).unwrap();
        let reply = client.fetch(q, &token).unwrap();
        assert_eq!(reply.revision, page.revision);
        if matches!(command, "open 1" | "review 1") {
            assert_eq!(&reply.items.first().unwrap().id, id);
        }
        if command == "review 1" {
            assert!(reply.diagnostics.iter().any(|d| d.contains("preview only")));
        }
        println!(
            "{command} · {} records · {} ms · {} bytes",
            reply.items.len(),
            reply.elapsed_ms,
            reply.response_bytes
        );
    }
    if let Some(cursor) = page.next {
        let next = Query {
            cursor,
            revision: Some(page.revision.clone()),
            ..page.query.clone()
        };
        let next = client.fetch(next, &token).unwrap();
        assert_eq!(next.revision, page.revision);
        assert!(next.items.iter().all(|c| &c.id != id));
    }
    for operation in ["health", "telemetry"] {
        let q = Query {
            operation,
            text: String::new(),
            revision: Some(page.revision.clone()),
            cursor: 0,
        };
        let report = client.fetch(q, &token).unwrap();
        assert!(!report.diagnostics.is_empty());
    }
    let stale = Query {
        revision: Some(format!("stale-{}", page.revision)),
        ..linked
    };
    assert_eq!(client.fetch(stale, &token).unwrap_err(), Failure::Stale);
}
