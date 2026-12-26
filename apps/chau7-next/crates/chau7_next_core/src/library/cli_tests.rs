//! No service or checkout required. Exercise the real child process boundary.
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

#[test]
fn cli_negotiates_revision_and_cancels_an_active_read() {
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
    std::fs::write(&binary,r#"#!/bin/sh
[ "$#" = 2 ] && [ "$1" = knowledge ] && [ "$2" = request ] || exit 2
IFS= read -r line || exit 2
case "$line" in
  *'"operation":"capabilities"'*) echo '{"schema_version":1,"ok":true,"status":"ok","revision":"pin","result":{"server":"aethyme-knowledge","input_schema":{"properties":{"operation":{"enum":["search"]}}}}}' ;;
  *'"request":"delay"'*) touch waiting; exec sleep 15 ;;
  *'"revision":"pin"'*) echo '{"schema_version":1,"ok":true,"status":"partial","revision":"pin","next_cursor":null,"result":{"citations":[]}}' ;;
  *) exit 2 ;;
esac
"#).unwrap();
    std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o700)).unwrap();
    let client = Library {
        binary: binary.clone(),
        root: root.clone(),
    };
    let q = Query {
        operation: "search",
        text: "x".into(),
        revision: None,
        cursor: 0,
    };
    let page = client.fetch(q.clone(), &Cancellation::default()).unwrap();
    assert_eq!(page.revision, "pin");
    assert!(page.partial && page.response_bytes > 0);
    let cancel = Cancellation::default();
    let token = cancel.clone();
    let handle = std::thread::spawn(move || {
        client.fetch(
            Query {
                text: "delay".into(),
                ..q
            },
            &token,
        )
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.join("waiting").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    cancel.cancel();
    assert_eq!(handle.join().unwrap().unwrap_err(), Failure::Cancelled);
    std::fs::remove_file(root.join("waiting")).unwrap();
    std::fs::remove_file(binary).unwrap();
    std::fs::remove_dir(root).unwrap();
}
