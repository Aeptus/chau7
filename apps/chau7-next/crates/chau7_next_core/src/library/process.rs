use super::*;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
const MAX: usize = 65536;

pub(super) fn call(
    client: &Library,
    request: Value,
    cancel: &Cancellation,
) -> Result<(Value, usize), Failure> {
    if cancel.stopped() {
        return Err(Failure::Cancelled);
    }
    let mut buffer = request.to_string().into_bytes();
    buffer.push(b'\n');
    if buffer.len() > MAX {
        return Err(Failure::TooLarge);
    }
    let mut child = Command::new(&client.binary)
        .args(["knowledge", "request"])
        .current_dir(&client.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Unavailable)?;
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let worker = std::thread::Builder::new()
        .name("library-io".into())
        .spawn(move || {
            input.write_all(&buffer)?;
            drop(input);
            let mut bytes = Vec::new();
            output.take(MAX as u64 + 1).read_to_end(&mut bytes)?;
            Ok::<_, std::io::Error>(bytes)
        });
    let Ok(worker) = worker else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Failure::Unavailable);
    };
    let outcome = loop {
        if cancel.stopped() {
            break Err(Failure::Cancelled);
        }
        if Instant::now() >= deadline {
            break Err(Failure::Timeout);
        }
        match child.try_wait() {
            Ok(Some(status)) if worker.is_finished() => break Ok(status.success()),
            Err(_) => break Err(Failure::Unavailable),
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    if outcome.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let success = outcome?;
    let bytes = worker
        .join()
        .map_err(|_| Failure::Unavailable)?
        .map_err(|_| Failure::Unavailable)?;
    if bytes.len() > MAX {
        return Err(Failure::TooLarge);
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| Failure::Incompatible)?;
    wire::validate(&value)?;
    if !success {
        return Err(Failure::Unavailable);
    }
    Ok((value, bytes.len()))
}
