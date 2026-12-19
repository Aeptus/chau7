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
