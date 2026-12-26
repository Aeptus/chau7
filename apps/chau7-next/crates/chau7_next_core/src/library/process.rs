//! One serialized MCP session per Help window. No knowledge payload cache.
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, TryLockError, mpsc};
use std::time::{Duration, Instant};

mod rpc;

const MAX: usize = 65536;
const POLL: Duration = Duration::from_millis(10);
const IDLE: Duration = Duration::from_secs(60);
type Frame = Result<Vec<u8>, Failure>;

#[derive(Debug)]
pub(super) struct Session {
    child: Arc<Mutex<Child>>,
    sender: mpsc::Sender<Vec<u8>>,
    replies: mpsc::Receiver<Frame>,
    negotiated: Option<(Vec<&'static str>, String)>,
    sequence: u64,
    bytes: usize,
}

pub(super) fn fetch(
    client: &Library,
    query: Query,
    cancel: &Cancellation,
) -> Result<Page, Failure> {
    let deadline = Instant::now() + Duration::from_secs(5);
    // Keep negotiation and the pinned read together. A superseded search
    // must not hold up the next one until a slow server finishes.
    let mut slot = loop {
        check(cancel, deadline)?;
        match client.session.try_lock() {
            Ok(slot) => break slot,
            Err(TryLockError::WouldBlock) => std::thread::sleep(POLL),
            Err(TryLockError::Poisoned(_)) => return Err(Failure::Unavailable),
        }
    };
    let mut session = match slot.take() {
        Some(s)
            if s.child
                .lock()
                .map_err(|_| Failure::Unavailable)?
                .try_wait()
                .map_err(|_| Failure::Unavailable)?
                .is_none() =>
        {
            s
        }
        _ => Session::start(client)?,
    };
    let result = session.page(query, cancel, deadline);
    if matches!(result, Err(Failure::Stale)) {
        // A complete stale reply leaves framing intact. Re-negotiate next time.
        session.negotiated = None;
        *slot = Some(session);
    } else if result.is_ok() {
        *slot = Some(session);
    } else {
        // Unblock a pending pipe read/write. The I/O worker owns reaping.
        if let Ok(mut child) = session.child.lock() {
            let _ = child.kill();
        }
    }
    result
}

fn check(cancel: &Cancellation, deadline: Instant) -> Result<(), Failure> {
    if cancel.stopped() {
        Err(Failure::Cancelled)
    } else if Instant::now() >= deadline {
        Err(Failure::Timeout)
    } else {
        Ok(())
    }
}

impl Session {
    fn start(client: &Library) -> Result<Self, Failure> {
        let mut child = Command::new(&client.binary)
            .args(["knowledge", "mcp"])
            .current_dir(&client.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Failure::Unavailable)?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let child = Arc::new(Mutex::new(child));
        let service = child.clone();
        // The session lock permits just one outstanding exchange. An interrupted
        // exchange discards both channels so no later caller can consume its reply.
        let (sender, receiver) = mpsc::channel::<Vec<u8>>();
        let (reply, replies) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("library-io".into())
            .spawn(move || {
                while let Ok(request) = receiver.recv_timeout(IDLE) {
                    let result = exchange(&mut input, &mut output, &request);
                    let failed = result.is_err();
                    if reply.send(result).is_err() || failed {
                        break;
                    }
                }
                // Dropping the last Library closes the channel even when idle.
                if let Ok(mut child) = service.lock() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            });
        if worker.is_err() {
            let mut child = child.lock().map_err(|_| Failure::Unavailable)?;
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::Unavailable);
        }
        Ok(Self {
            child,
            sender,
            replies,
            negotiated: None,
            sequence: 0,
            bytes: 0,
        })
    }

    fn exchange(&mut self, request: Vec<u8>, cancel: &Cancellation, deadline: Instant) -> Frame {
        check(cancel, deadline)?;
        self.sender
            .send(request)
            .map_err(|_| Failure::Unavailable)?;
        loop {
            check(cancel, deadline)?;
            match self.replies.recv_timeout(POLL) {
                Ok(result) => {
                    let bytes = result?;
                    self.bytes += bytes.len();
                    return Ok(bytes);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Failure::Unavailable),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

fn exchange(input: &mut impl Write, output: &mut impl BufRead, request: &[u8]) -> Frame {
    input.write_all(request).map_err(|_| Failure::Unavailable)?;
    let mut bytes = Vec::new();
    // JSON-RPC nests a JSON string. Allow escaping plus a bounded envelope.
    const OUTER: usize = MAX * 2 + 1024;
    output
        .take(OUTER as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| Failure::Unavailable)?;
    if bytes.len() > OUTER {
        return Err(Failure::TooLarge);
    }
    if !bytes.ends_with(b"\n") {
        return Err(Failure::Unavailable);
    }
    Ok(bytes)
}
