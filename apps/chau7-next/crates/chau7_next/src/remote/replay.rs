//! A stream is created only for a terminal the phone actually viewed. The
//! registry's small tab numbers are reusable after a restart, so only a random
//! stream ID and an exact byte position authorize a continuation.
use std::collections::VecDeque;
use uuid::Uuid;

use chau7_next_core::remote::frame::RemoteFrame;

const STREAMS: usize = 8;
const WINDOW: usize = 200_000;
pub(super) const POSITIONED: u8 = 0x04;

#[derive(serde::Deserialize, Clone, Copy)]
pub(super) struct Cursor {
    stream: Uuid,
    offset: u64,
}

impl Cursor {
    pub fn requested(frame: &RemoteFrame) -> Option<Self> {
        #[derive(serde::Deserialize)]
        struct Request {
            resume: Cursor,
        }
        serde_json::from_slice::<Request>(&frame.payload)
            .ok()
            .map(|r| r.resume)
    }

    /// The position is before the bytes of a delta, or immediately after
    /// the captured screen for a full replacement. Timing stays inside it.
    pub fn wrap(self, frame: &mut RemoteFrame, delta: bool) {
        let mut bytes = Vec::with_capacity(25 + frame.payload.len());
        bytes.push(u8::from(delta));
        bytes.extend_from_slice(self.stream.as_bytes());
        bytes.extend_from_slice(&self.offset.to_le_bytes());
        bytes.append(&mut frame.payload);
        frame.payload = bytes;
        frame.flags |= POSITIONED;
    }
}

struct Stream {
    session: u64,
    end: Cursor,
    bytes: VecDeque<u8>,
}

#[derive(Default)]
pub(super) struct Replay(VecDeque<Stream>);

impl Replay {
    pub fn retain(&mut self, present: impl Fn(u64) -> bool) {
        self.0.retain(|stream| present(stream.session));
    }

    pub fn checkpoint(&mut self, session: u64) -> Cursor {
        self.0.retain(|s| s.session != session);
        if self.0.len() >= STREAMS {
            self.0.pop_front();
        }
        let end = Cursor {
            stream: Uuid::new_v4(),
            offset: 0,
        };
        self.0.push_back(Stream {
            session,
            end,
            bytes: VecDeque::new(),
        });
        end
    }

    pub fn append(&mut self, session: u64, data: &[u8]) -> Option<Cursor> {
        let s = self.0.iter_mut().find(|s| s.session == session)?;
        let start = s.end;
        s.end.offset += data.len() as u64;
        let tail = &data[data.len().saturating_sub(WINDOW)..];
        s.bytes
            .drain(..(s.bytes.len() + tail.len()).saturating_sub(WINDOW));
        s.bytes.extend(tail);
        Some(start)
    }

    pub fn missing(&mut self, session: u64, cursor: Cursor) -> Option<Vec<u8>> {
        let i = self
            .0
            .iter()
            .position(|s| s.session == session && s.end.stream == cursor.stream)?;
        let s = &self.0[i];
        let count = usize::try_from(s.end.offset.checked_sub(cursor.offset)?).ok()?;
        let start = s.bytes.len().checked_sub(count)?;
        let bytes = s.bytes.range(start..).copied().collect();
        let stream = self.0.remove(i)?;
        self.0.push_back(stream);
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_suffix_only_within_the_same_window() {
        let mut replay = Replay::default();
        let first = replay.checkpoint(1);
        replay.append(1, b"x");
        let next = replay.append(1, &vec![7; WINDOW]).unwrap();
        assert!(replay.missing(1, first).is_none());
        assert_eq!(replay.missing(1, next).unwrap(), vec![7; WINDOW]);
        assert!(replay.missing(2, next).is_none());
        assert!(
            replay
                .missing(
                    1,
                    Cursor {
                        offset: u64::MAX,
                        ..next
                    }
                )
                .is_none()
        );
        let end = replay.append(1, b"").unwrap();
        assert!(replay.missing(1, end).unwrap().is_empty());
        replay.checkpoint(1);
        assert!(replay.missing(1, end).is_none());
        for session in 2..12 {
            replay.checkpoint(session);
        }
        assert!(replay.append(1, b"expired").is_none());
        assert_eq!(replay.0.len(), STREAMS);
    }
}
