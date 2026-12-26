//! Exercise the real child process boundary without an installed service.
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

const FIXTURE: &str = r#"#!/bin/sh
[ "$#" = 2 ] && [ "$1" = knowledge ] && [ "$2" = mcp ] || exit 2
echo "$$" >> launches
id=0
while IFS= read -r line; do
  case "$line" in
    *'"method":"notifications/initialized"'*) [ "$id" = 1 ] || exit 3; initialized=1; continue ;;
    *'"method":"initialize"'*) [ "$id" = 0 ] || exit 4
       result='{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"aethyme-knowledge"}}' ;;
    *'"method":"tools/call"'*)
       [ "$initialized" = 1 ] || exit 5
       case "$line" in *'"collection":"public"'*) ;; *) exit 6 ;; esac
       error=false
       case "$line" in
         *'"operation":"capabilities"'*)
           echo "probe" >> probes
           pin=pin; if [ -e moved ]; then pin=new; fi
           text='{\"schema_version\":1,\"ok\":true,\"status\":\"ok\",\"revision\":\"'"$pin"'\",\"result\":{\"server\":\"aethyme-knowledge\",\"write_authorized\":false,\"collections\":[\"public\"],\"input_schema\":{\"properties\":{\"operation\":{\"enum\":[\"search\",\"context\"]}}}}}' ;;
         *'"request":"delay"'*) touch waiting; exec sleep 15 ;;
         *'"request":"oversize"'*) printf '%140000d\n' 0; exit 0 ;;
         *'"revision":"pin"'*) if [ -e moved ]; then
              error=true
              text='{\"schema_version\":1,\"ok\":false,\"status\":\"stale\"}'
           else text='{\"schema_version\":1,\"ok\":true,\"status\":\"partial\",\"revision\":\"pin\",\"next_cursor\":null,\"result\":{\"citations\":[]}}'; fi ;;
         *) exit 7 ;;
       esac
       case "$line" in *'"request":"wrong"'*) id=101 ;; esac
       result='{"isError":'"$error"',"content":[{"type":"text","text":"'"$text"'"}]}' ;;
    *) exit 8 ;;
  esac
  id=$((id+1))
  printf '{"jsonrpc":"2.0","id":%d,"result":%s}\n' "$id" "$result"
done
"#;

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn setup() -> (Fixture, Library) {
    let root = std::env::temp_dir().join(format!(
        "reading-room-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let binary = root.join("fixture");
    std::fs::write(&binary, FIXTURE).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
    (
        Fixture(root.clone()),
        Library {
            binary,
            root,
            session: Default::default(),
        },
    )
}

fn search(text: &str) -> Query {
    Query {
        operation: "search",
        text: text.into(),
        revision: Some("pin".into()),
        cursor: 0,
    }
}

#[test]
fn shared_child_rechecks_each_pin() {
    let (fixture, client) = setup();
    let first = client
        .fetch(
            Query {
                revision: None,
                ..search("one")
            },
            &Cancellation::default(),
        )
        .unwrap();
    let second = client
        .clone()
        .fetch(search("two"), &Cancellation::default())
        .unwrap();
    assert!(first.partial && second.partial);
    assert_eq!(first.revision, "pin");
    assert!(first.response_bytes > second.response_bytes && second.response_bytes > 0);
    std::fs::write(client.root.join("moved"), "").unwrap();
    assert_eq!(
        client
            .fetch(search("three"), &Cancellation::default())
            .unwrap_err(),
        Failure::Stale
    );
    // Stale replies invalidate the negotiated pin, but leave the stream usable.
    assert_eq!(
        client
            .fetch(search("four"), &Cancellation::default())
            .unwrap_err(),
        Failure::Stale
    );
    for (file, count) in [("launches", 1), ("probes", 2)] {
        assert_eq!(
            std::fs::read_to_string(fixture.0.join(file))
                .unwrap()
                .lines()
                .count(),
            count
        );
    }
}

#[test]
fn failed_transport_is_discarded() {
    let (fixture, client) = setup();
    for (text, expected) in [
        ("wrong", Failure::Incompatible),
        ("oversize", Failure::TooLarge),
    ] {
        assert_eq!(
            client
                .fetch(search(text), &Cancellation::default())
                .unwrap_err(),
            expected
        );
    }
    assert_reaped(&fixture);
    client
        .fetch(search("retry"), &Cancellation::default())
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(fixture.0.join("launches"))
            .unwrap()
            .lines()
            .count(),
        3
    );
}

#[test]
fn cancelling_an_active_read_allows_a_fresh_child() {
    let (fixture, client) = setup();
    let cancel = Cancellation::default();
    let token = cancel.clone();
    let reader = client.clone();
    let handle = std::thread::spawn(move || reader.fetch(search("delay"), &token));
    let deadline = Instant::now() + Duration::from_secs(3);
    while !client.root.join("waiting").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(client.root.join("waiting").exists());
    cancel.cancel();
    assert_eq!(handle.join().unwrap().unwrap_err(), Failure::Cancelled);
    assert_reaped(&fixture);
    client
        .fetch(search("retry"), &Cancellation::default())
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(fixture.0.join("launches"))
            .unwrap()
            .lines()
            .count(),
        2
    );
}

#[test]
fn concurrent_clones_keep_request_ids_in_order() {
    let (fixture, client) = setup();
    let another = client.clone();
    let pending =
        std::thread::spawn(move || another.fetch(search("one"), &Cancellation::default()));
    let result = client
        .fetch(search("two"), &Cancellation::default())
        .unwrap();
    assert_eq!(result.query.text, "two");
    assert_eq!(pending.join().unwrap().unwrap().query.text, "one");
    assert_eq!(
        std::fs::read_to_string(fixture.0.join("launches"))
            .unwrap()
            .lines()
            .count(),
        1
    );
}

// A zombie still has a PID. Check the actual fixture children after the
// asynchronous I/O worker has had a chance to wait for each one.
fn assert_reaped(fixture: &Fixture) {
    let ids = std::fs::read_to_string(fixture.0.join("launches")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    for id in ids.lines() {
        loop {
            let output = std::process::Command::new("ps")
                .args(["-p", id, "-o", "pid="])
                .output()
                .unwrap();
            if output.status.code() == Some(1) && output.stdout.is_empty() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "child {id} still present: {output:?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn closing_the_last_reader_reaps_the_child_after_each_reopen() {
    let (fixture, client) = setup();
    for _ in 0..3 {
        let reader = Library {
            binary: client.binary.clone(),
            root: client.root.clone(),
            session: Default::default(),
        };
        let other = reader.clone();
        let token = Cancellation::default();
        reader.fetch(search("open"), &token).unwrap();
        drop(reader);
        for _ in 0..20 {
            other.fetch(search("repeat"), &token).unwrap();
        }
        other
            .fetch(
                Query {
                    revision: None,
                    ..search("fresh")
                },
                &token,
            )
            .unwrap();
        assert_eq!(
            other
                .fetch(
                    Query {
                        operation: "read",
                        ..search("unsupported")
                    },
                    &token
                )
                .unwrap_err(),
            Failure::Incompatible
        );
        other.fetch(search("recover"), &token).unwrap();
        drop(other);
        assert_reaped(&fixture);
    }
    for (file, count) in [("launches", 6), ("probes", 12)] {
        assert_eq!(
            std::fs::read_to_string(fixture.0.join(file))
                .unwrap()
                .lines()
                .count(),
            count
        );
    }
}

#[test]
fn pinned_navigation_reuses_only_negotiated_methods() {
    let (fixture, client) = setup();
    let token = Cancellation::default();
    let count = || {
        std::fs::read_to_string(fixture.0.join("probes"))
            .unwrap()
            .lines()
            .count()
    };
    client.fetch(search("one"), &token).unwrap();
    client
        .fetch(
            Query {
                operation: "context",
                ..search("two")
            },
            &token,
        )
        .unwrap();
    assert_eq!(count(), 1);
    client
        .fetch(
            Query {
                revision: None,
                ..search("fresh")
            },
            &token,
        )
        .unwrap();
    assert_eq!(count(), 2);
    let unknown = Query {
        operation: "impact",
        ..search("unsupported")
    };
    assert_eq!(
        client.fetch(unknown, &token).unwrap_err(),
        Failure::Incompatible
    );
    assert_eq!(count(), 3);
}

#[test]
fn operator_rejects_unknown_actions_before_launch() {
    let (fixture, client) = setup();
    for frame in [
        json!({"operation":"transition"}),
        json!({"action":"publish"}),
        json!({"operation":"editorial","schema_version":1}),
    ] {
        assert_eq!(client.operate(&frame), Err(Failure::Denied));
    }
    assert!(!fixture.0.join("launches").exists());
}

#[test]
#[ignore = "uses an operator-owned disposable catalogue and pinned experiment adapter"]
fn explicit_operator_round_trip() {
    let client = Library::configured().unwrap();
    let page = client
        .fetch(
            Query::for_input("viewport", None, None).unwrap(),
            &Cancellation::default(),
        )
        .unwrap();
    let id = page.items.first().unwrap().id.clone();
    let call = |frame: Value| client.operate(&frame).unwrap();
    let edit = |action: &str| json!({"operation":"editorial","schema_version":1,"revision":page.revision,"request":id,"edit":{"action":action}});
    let info = call(edit("inspect"));
    assert!(info["result"]["body"].is_string(), "{info}");
    let mut draft = edit("correct");
    draft["edit"]["body"] = json!("Test wording");
    draft["edit"]["rationale"] = json!("Client integration test");
    let preview = call(draft);
    assert_eq!(preview["result"]["preview"], true);
    let frame = preview["result"]["confirmation"].clone();
    let saved = call(frame.clone());
    assert_eq!(saved["result"]["preview"], false);
    assert_eq!(call(frame)["status"], "stale");
    let opened = client
        .fetch(
            Query {
                operation: "review",
                revision: Some(saved["revision"].as_str().unwrap().into()),
                text: saved["result"]["id"].as_str().unwrap().into(),
                cursor: 0,
            },
            &Cancellation::default(),
        )
        .unwrap();
    assert_eq!(opened.items[0].excerpt, "Test wording");
    let mut step = call(json!({"action":"inspect"}));
    for action in ["plan", "baseline", "start", "compare", "verify"] {
        step = call(json!({"action":action,"revision":step["revision"]}));
        assert_eq!(step["ok"], true, "{action}");
    }
    assert_eq!(step["status"], "verified");
    assert_ne!(step["verified_gain"], true);
}
