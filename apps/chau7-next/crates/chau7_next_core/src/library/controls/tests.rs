use super::*;

fn invoke(script: &str, pipe: Stdio, timeout: Duration) -> Result<Value, Failure> {
    let mut child = Command::new("sh")
        .args(["-c", script])
        .stdin(pipe)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let result = run(&mut child, Vec::new(), Instant::now() + timeout);
    assert!(
        child.try_wait().unwrap().is_some(),
        "operator still running"
    );
    result
}

#[test]
fn operator_reaps_on_bad_setup_timeout_and_oversized_output() {
    let deadline = Duration::from_secs(3);
    assert_eq!(
        invoke("exec sleep 10", Stdio::null(), deadline),
        Err(Failure::Unavailable)
    );
    assert_eq!(
        invoke("exec sleep 10", Stdio::piped(), Duration::from_millis(40)),
        Err(Failure::Timeout)
    );
    assert_eq!(
        invoke(
            "dd if=/dev/zero bs=65537 count=1 2>/dev/null; exec sleep 10",
            Stdio::piped(),
            deadline
        ),
        Err(Failure::TooLarge)
    );
}

#[test]
fn operator_requires_successful_exit_for_an_ok_reply() {
    let reply = r#"echo '{"ok":true,"status":"ok","revision":"r"}'"#;
    let deadline = Duration::from_secs(3);
    assert_eq!(
        invoke(reply, Stdio::piped(), deadline).unwrap()["revision"],
        "r"
    );
    assert_eq!(
        invoke(&format!("{reply}; exit 1"), Stdio::piped(), deadline),
        Err(Failure::Incompatible)
    );
}
