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
       case "$line" in
         *'"operation":"capabilities"'*)
           echo "probe" >> probes
           pin=pin; if [ -e moved ]; then pin=new; fi
           text='{\"schema_version\":1,\"ok\":true,\"status\":\"ok\",\"revision\":\"'"$pin"'\",\"result\":{\"server\":\"aethyme-knowledge\",\"write_authorized\":false,\"collections\":[\"public\"],\"input_schema\":{\"properties\":{\"operation\":{\"enum\":[\"search\"]}}}}}' ;;
         *'"request":"delay"'*) touch waiting; exec sleep 15 ;;
         *'"request":"oversize"'*) printf '%140000d\n' 0; exit 0 ;;
         *'"revision":"pin"'*) text='{\"schema_version\":1,\"ok\":true,\"status\":\"partial\",\"revision\":\"pin\",\"next_cursor\":null,\"result\":{\"citations\":[]}}' ;;
         *) exit 7 ;;
       esac
       case "$line" in *'"request":"wrong"'*) id=101 ;; esac
       result='{"isError":false,"content":[{"type":"text","text":"'"$text"'"}]}' ;;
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
    let (_fixture, client) = setup();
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
    for (file, count) in [("launches", 1), ("probes", 3)] {
        assert_eq!(
            std::fs::read_to_string(client.root.join(file))
                .unwrap()
                .lines()
                .count(),
            count
        );
    }
}

#[test]
fn failed_transport_is_discarded() {
    let (_fixture, client) = setup();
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
    client
        .fetch(search("retry"), &Cancellation::default())
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(client.root.join("launches"))
            .unwrap()
            .lines()
            .count(),
        3
    );
}

#[test]
fn cancelling_an_active_read_allows_a_fresh_child() {
    let (_fixture, client) = setup();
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
    client
        .fetch(search("retry"), &Cancellation::default())
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(client.root.join("launches"))
            .unwrap()
            .lines()
            .count(),
        2
    );
}

#[test]
fn concurrent_clones_keep_request_ids_in_order() {
    let (_fixture, client) = setup();
    let another = client.clone();
    let pending =
        std::thread::spawn(move || another.fetch(search("one"), &Cancellation::default()));
    let result = client
        .fetch(search("two"), &Cancellation::default())
        .unwrap();
    assert_eq!(result.query.text, "two");
    assert_eq!(pending.join().unwrap().unwrap().query.text, "one");
    assert_eq!(
        std::fs::read_to_string(client.root.join("launches"))
            .unwrap()
            .lines()
            .count(),
        1
    );
}
