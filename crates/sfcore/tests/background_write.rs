//! Cancellation and identity for background writes.
//!
//! `sf_cancel_task` used to only set a status string: the write carried on, left its partial
//! file at the caller's path, and then overwrote `cancelled` with `succeeded`. A slow earlier
//! export could also finish after a newer task and publish its outcome as that task's.

use sfcore::background::{publish, write_atomically, WriteResult, CHUNK};
use std::sync::atomic::AtomicBool;

fn payload(rows: usize) -> String {
    (0..rows)
        .map(|i| format!("{{\"Address\":\"https://example.com/{i}\"}}\n"))
        .collect()
}

#[tokio::test]
async fn an_uncancelled_write_lands_at_the_requested_path() {
    let dir = sfcore::tempdir::TempDir::new("bg-write");
    let path = dir.join("out.ndjson");
    let token = AtomicBool::new(false);
    let body = payload(10);

    assert_eq!(
        write_atomically(&path, &body, &token).await,
        WriteResult::Committed
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        body,
        "the committed file must carry the whole payload"
    );
    assert!(
        !path.with_extension("part").exists(),
        "the temporary file must be gone after a commit"
    );
}

#[tokio::test]
async fn a_write_cancelled_up_front_leaves_nothing_behind() {
    let dir = sfcore::tempdir::TempDir::new("bg-cancel");
    let path = dir.join("out.ndjson");
    let token = AtomicBool::new(true);

    assert_eq!(
        write_atomically(&path, &payload(10), &token).await,
        WriteResult::Cancelled
    );
    assert!(
        !path.exists(),
        "a cancelled write must not leave a partial file at the caller's path"
    );
    assert!(
        !path.with_extension("part").exists(),
        "a cancelled write must not leave its temporary file either"
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("read dir").count(),
        0,
        "the directory must be empty"
    );
}

#[tokio::test]
async fn a_write_cancelled_mid_flight_stops_and_leaves_nothing() {
    let dir = sfcore::tempdir::TempDir::new("bg-midcancel");
    let path = dir.join("out.ndjson");
    // Several chunks, so the loop reaches a cancellation check with work still to do.
    let body = payload(20_000);
    assert!(
        body.len() > CHUNK * 3,
        "the fixture must span several chunks, was {} bytes",
        body.len()
    );

    let token = std::sync::Arc::new(AtomicBool::new(false));
    let flipper = token.clone();
    let task = tokio::spawn(async move { write_atomically(&path, &body, &flipper).await });
    // Let the write reach the loop, then cancel.
    tokio::task::yield_now().await;
    token.store(true, std::sync::atomic::Ordering::SeqCst);

    assert_eq!(task.await.expect("join"), WriteResult::Cancelled);
    assert!(
        !dir.join("out.ndjson").exists(),
        "the partial export must not be left at the caller's path"
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("read dir").count(),
        0,
        "no temporary file may survive a cancel"
    );
}

#[test]
fn only_the_current_task_publishes_its_outcome() {
    // The newer task has replaced the state; the older one must report nothing.
    assert_eq!(
        publish("export-2", "export-1", false, &WriteResult::Committed),
        None,
        "a late finisher must not overwrite a newer task's status"
    );
    // The current task does publish, in every outcome.
    assert_eq!(
        publish("export-1", "export-1", false, &WriteResult::Committed),
        Some("succeeded")
    );
    assert_eq!(
        publish("export-1", "export-1", true, &WriteResult::Committed),
        Some("cancelled"),
        "a cancel wins over a write that had already finished"
    );
    assert_eq!(
        publish(
            "export-1",
            "export-1",
            false,
            &WriteResult::Failed("disk full".into())
        ),
        Some("failed")
    );
    assert_eq!(
        publish("export-1", "export-1", false, &WriteResult::Cancelled),
        Some("cancelled")
    );
}

/// A writer is cancellable at any point, including after the first chunk.
///
/// The MCP-level regression covers the whole path but its window is a few hundred milliseconds;
/// this pins the property itself so a `fs::write` cannot quietly come back in its place.
#[tokio::test]
async fn cancelling_mid_stream_stops_before_the_payload_is_complete() {
    use std::sync::atomic::Ordering;
    let dir = sfcore::tempdir::TempDir::new("bg-bite");
    let path = dir.join("out.ndjson");
    let body = payload(50_000);
    assert!(body.len() > CHUNK * 5, "fixture must span many chunks");

    let token = std::sync::Arc::new(AtomicBool::new(false));
    let flipper = token.clone();
    let writer = tokio::spawn(async move { write_atomically(&path, &body, &flipper).await });

    // Let a few chunks land, then cancel. The write is many chunks long, so it is still running.
    for _ in 0..3 {
        tokio::task::yield_now().await;
    }
    token.store(true, Ordering::SeqCst);

    assert_eq!(writer.await.expect("join"), WriteResult::Cancelled);
    assert!(
        !dir.join("out.ndjson").exists(),
        "a cancelled write must not publish a partial file"
    );
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("read dir").count(),
        0,
        "nothing may survive a cancel"
    );
}
