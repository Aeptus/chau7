//! C8 reader with isolated operator requests. No catalogue, policy engine, shell or local index.
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[cfg(all(test, unix))]
mod cli_tests;
pub mod controls;
mod metrics;
mod navigation;
mod process;
mod quality;
#[cfg(test)]
mod tests;
mod wire;

#[derive(Clone, Debug)]
pub struct Library {
    binary: PathBuf,
    root: PathBuf,
    session: Arc<std::sync::Mutex<Option<process::Session>>>,
}

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn stopped(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub operation: &'static str,
    pub text: String,
    pub revision: Option<String>,
    pub cursor: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Citation {
    pub id: String,
    pub title: String,
    pub path: String,
    pub start_line: Option<u64>,
    pub end_line: Option<u64>,
    pub status: String,
    pub kind: String,
    pub revision: String,
    pub source_revision: Option<String>,
    pub language: Option<String>,
    pub origin: Option<String>,
    #[serde(default)]
    pub excerpt: String,
    pub edition: Option<String>,
    pub domain: Option<String>,
    pub audience: Option<String>,
    #[serde(default)]
    pub relations: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Page {
    pub query: Query,
    pub revision: String,
    pub next: Option<usize>,
    pub partial: bool,
    pub items: Vec<Citation>,
    pub diagnostics: Vec<String>,
    pub elapsed_ms: u128,
    pub response_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Unavailable,
    Incompatible,
    Cancelled,
    Timeout,
    Stale,
    Denied,
    Invalid,
    TooLarge,
}

const READ_METHODS: &[&str] = &[
    "search",
    "read",
    "impact",
    "context",
    "review",
    "telemetry",
    "health",
    "explain",
    "neighborhood",
];

impl Query {
    fn read_operation(name: &str) -> Option<&'static str> {
        READ_METHODS.iter().copied().find(|&op| op == name)
    }

    fn within_bounds(text: &str, cursor: usize) -> bool {
        text.len() <= 2048 && cursor < 32
    }

    /// Restore a read-only query without silently losing its revision pin.
    pub fn pinned(operation: &str, text: &str, pin: &str, cursor: usize) -> Option<Self> {
        if !Self::within_bounds(text, cursor)
            || pin.is_empty()
            || pin.len() > 256
            || pin.chars().any(char::is_control)
        {
            return None;
        }
        Some(Self {
            operation: Self::read_operation(operation)?,
            text: text.to_owned(),
            revision: Some(pin.to_owned()),
            cursor,
        })
    }
}

impl Library {
    /// Explicit operator configuration, independent of the focused terminal.
    pub fn configured() -> Option<Self> {
        if std::env::var("CHAU7_KNOWLEDGE_C8").as_deref() != Ok("1") {
            return None;
        }
        let binary = PathBuf::from(std::env::var_os("CHAU7_KNOWLEDGE_BIN")?);
        let root = PathBuf::from(std::env::var_os("CHAU7_KNOWLEDGE_ROOT")?);
        (binary.is_absolute() && root.is_absolute()).then_some(Self {
            binary,
            root,
            session: Default::default(),
        })
    }

    /// The same repository used by both the reader and its operator controls.
    pub fn repository_root(&self) -> &std::path::Path {
        &self.root
    }

    /// Call on a background worker. Every page is bound to the initial generation.
    pub fn fetch(&self, query: Query, cancel: &Cancellation) -> Result<Page, Failure> {
        let start = std::time::Instant::now();
        if !Query::within_bounds(&query.text, query.cursor)
            || (query.cursor != 0 && query.revision.is_none())
            || Query::read_operation(query.operation).is_none()
        {
            return Err(Failure::Invalid);
        }
        let mut page = process::fetch(self, query, cancel)?;
        page.elapsed_ms = start.elapsed().as_millis();
        Ok(page)
    }
}
