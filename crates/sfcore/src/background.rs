//! Background file writes that a caller can cancel, and that only publish while current.
//!
//! `sf_cancel_task` used to set a status string while the write carried on: the partial file
//! stayed on disk and the writer overwrote `cancelled` with `succeeded` when it finished. A write
//! is now cancellable between chunks, writes to a sibling temporary file and renames it into
//! place only after the last cancellation check, and publishes its outcome only while its own
//! task id is still the current one.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// What happened to a background write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteResult {
    /// The payload is at the requested path.
    Committed,
    /// The token flipped; nothing was left behind.
    Cancelled,
    /// The write failed; nothing was left behind.
    Failed(String),
}

/// How many bytes go to disk between cancellation checks.
///
/// Small enough that a cancel is noticed quickly, large enough that the syscall count stays
/// reasonable for a large export.
pub const CHUNK: usize = 64 * 1024;

/// Write `body` to `path`, stopping as soon as `token` flips.
///
/// The bytes go to `<path>.part` first and are renamed into place only on success, so a caller
/// never sees a half-written export at the path it asked for.
pub async fn write_atomically(path: &Path, body: &str, token: &AtomicBool) -> WriteResult {
    let partial = path.with_extension("part");
    let result = write_chunks(&partial, body, token).await;
    match result {
        Ok(()) => match tokio::fs::rename(&partial, path).await {
            Ok(()) => WriteResult::Committed,
            Err(e) => {
                let _ = tokio::fs::remove_file(&partial).await;
                WriteResult::Failed(e.to_string())
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {
            let _ = tokio::fs::remove_file(&partial).await;
            WriteResult::Cancelled
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&partial).await;
            WriteResult::Failed(e.to_string())
        }
    }
}

async fn write_chunks(path: &Path, body: &str, token: &AtomicBool) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;

    let mut file = tokio::fs::File::create(path).await?;
    for chunk in body.as_bytes().chunks(CHUNK) {
        if token.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "cancelled",
            ));
        }
        file.write_all(chunk).await?;
        // Yield between chunks, so a cancel posted while the write is in flight is observed
        // before the next one rather than after the whole file.
        tokio::task::yield_now().await;
    }
    file.flush().await
}

/// The status to publish, or `None` when this task is no longer the current one.
///
/// A slower earlier task finishing after a newer one started must not report its own outcome as
/// the newer task's.
pub fn publish(
    current_id: &str,
    my_id: &str,
    cancelled: bool,
    result: &WriteResult,
) -> Option<&'static str> {
    if current_id != my_id {
        return None;
    }
    Some(match (cancelled, result) {
        (true, _) => "cancelled",
        (false, WriteResult::Committed) => "succeeded",
        (false, WriteResult::Cancelled) => "cancelled",
        (false, WriteResult::Failed(_)) => "failed",
    })
}
