//! Read-only C8 consumer. No catalogue, policy engine, shell or local index.
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[cfg(all(test, unix))]
mod cli_tests;
mod metrics;
mod process;
#[cfg(test)]
mod tests;
mod wire;

#[derive(Clone, Debug)]
pub struct Library {
    binary: PathBuf,
    root: PathBuf,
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

impl Library {
    /// Explicit operator configuration, independent of the focused terminal.
    pub fn configured() -> Option<Self> {
        if std::env::var("CHAU7_KNOWLEDGE_C8").as_deref() != Ok("1") {
            return None;
        }
        let binary = PathBuf::from(std::env::var_os("CHAU7_KNOWLEDGE_BIN")?);
        let root = PathBuf::from(std::env::var_os("CHAU7_KNOWLEDGE_ROOT")?);
        (binary.is_absolute() && root.is_absolute()).then_some(Self { binary, root })
    }

    /// Call on a background worker. Every page is bound to the initial generation.
    pub fn fetch(&self, query: Query, cancel: &Cancellation) -> Result<Page, Failure> {
        let start = std::time::Instant::now();
        if query.text.len() > 2048
            || query.cursor >= 32
            || (query.cursor != 0 && query.revision.is_none())
            || !matches!(
                query.operation,
                "search"
                    | "read"
                    | "impact"
                    | "context"
                    | "review"
                    | "telemetry"
                    | "health"
                    | "explain"
                    | "neighborhood"
            )
        {
            return Err(Failure::Invalid);
        }
        let (caps, bytes) = process::call(
            self,
            json!({"schema_version":1,"operation":"capabilities"}),
            cancel,
        )?;
        let revision = wire::negotiate(&caps, &query)?;
        let request = json!({"schema_version":1,"operation":query.operation,"revision":revision,
            "request":query.text,"limit":6,"cursor":query.cursor});
        let (reply, size) = process::call(self, request, cancel)?;
        if cancel.stopped() {
            return Err(Failure::Cancelled);
        }
        let mut page = wire::decode(reply, query, revision)?;
        page.elapsed_ms = start.elapsed().as_millis();
        page.response_bytes = bytes + size;
        Ok(page)
    }
}
