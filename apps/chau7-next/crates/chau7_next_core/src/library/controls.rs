//! Fixed, short-lived operator processes. Read sessions never gain write permission.
use super::*;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

impl Library {
    pub fn editor_enabled(&self) -> bool {
        std::env::var_os("AETHYME_KNOWLEDGE_EDITOR_ROOT")
            .is_some_and(|p| p == self.root.as_os_str())
            && ["K2", "K4", "K6"]
                .iter()
                .all(|key| std::env::var(format!("AETHYME_KNOWLEDGE_{key}")).as_deref() == Ok("1"))
    }

    pub fn experiment_enabled(&self) -> bool {
        ["CHAU7_EXPERIMENT_BIN", "CHAU7_EXPERIMENT_CONFIG"]
            .iter()
            .all(|key| {
                std::env::var_os(key).is_some_and(|v| std::path::Path::new(&v).is_absolute())
            })
    }

    /// The caller must display a preview before passing its confirmation frame.
    pub fn operate(&self, frame: &Value) -> Result<Value, Failure> {
        let mut command = if frame.get("operation").is_some() {
            if !self.editor_enabled()
                || frame["operation"] != "editorial"
                || frame["schema_version"] != 1
                || !frame["revision"].is_string()
                || !frame["edit"].is_object()
            {
                return Err(Failure::Denied);
            }
            let mut cmd = Command::new(&self.binary);
            cmd.args(["knowledge", "editorial"]);
            cmd
        } else {
            if !self.experiment_enabled()
                || !matches!(
                    frame["action"].as_str(),
                    Some(
                        "pause"
                            | "resume"
                            | "inspect"
                            | "plan"
                            | "baseline"
                            | "start"
                            | "stop"
                            | "compare"
                            | "verify"
                    )
                )
            {
                return Err(Failure::Denied);
            }
            Command::new(std::env::var_os("CHAU7_EXPERIMENT_BIN").ok_or(Failure::Unavailable)?)
        };
        let mut bytes = serde_json::to_vec(frame).map_err(|_| Failure::Invalid)?;
        bytes.push(b'\n');
        if bytes.len() > 32768 {
            return Err(Failure::TooLarge);
        }
        command.current_dir(&self.root);
        exchange(command, bytes)
    }
}

fn exchange(mut command: Command, bytes: Vec<u8>) -> Result<Value, Failure> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Unavailable)?;
    run(&mut child, bytes, Instant::now() + Duration::from_secs(8))
}

fn run(child: &mut Child, bytes: Vec<u8>, deadline: Instant) -> Result<Value, Failure> {
    let result = communicate(child, bytes, deadline);
    if result.is_err() {
        // This also covers pipe setup and failure to start the I/O worker.
        // kill and wait are harmless if try_wait already reaped the process.
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn communicate(child: &mut Child, bytes: Vec<u8>, deadline: Instant) -> Result<Value, Failure> {
    use std::sync::mpsc::{self, RecvTimeoutError};
    let mut input = child.stdin.take().ok_or(Failure::Unavailable)?;
    let output = child.stdout.take().ok_or(Failure::Unavailable)?;
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("operator-io".into())
        .spawn(move || {
            let mut buf = Vec::new();
            let result = input.write_all(&bytes);
            drop(input);
            let _ = sender.send(
                result
                    .and_then(|_| output.take(65537).read_to_end(&mut buf))
                    .map(|_| buf),
            );
        })
        .map_err(|_| Failure::Unavailable)?;
    let buf = receiver
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|err| match err {
            RecvTimeoutError::Timeout => Failure::Timeout,
            RecvTimeoutError::Disconnected => Failure::Unavailable,
        })?
        .map_err(|_| Failure::Unavailable)?;
    if buf.len() > 65536 {
        return Err(Failure::TooLarge);
    }
    let status = loop {
        match child.try_wait().map_err(|_| Failure::Unavailable)? {
            Some(exit) => break exit,
            None if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(12)),
            None => return Err(Failure::Timeout),
        }
    };
    let result: Value = serde_json::from_slice(&buf).map_err(|_| Failure::Incompatible)?;
    if !result["ok"].is_boolean()
        || !result["status"].is_string()
        || (result["ok"] == true && (!status.success() || !result["revision"].is_string()))
    {
        return Err(Failure::Incompatible);
    }
    Ok(result)
}

#[cfg(all(test, unix))]
mod tests;
