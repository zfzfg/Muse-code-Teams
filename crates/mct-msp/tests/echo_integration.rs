//! Integration test against the real local Muse CLI using the free
//! `echo` provider (`--provider echo --no-session-log`). Skipped
//! (passes trivially) when no Muse binary is locatable.

use mct_msp::locator;
use mct_msp::protocol::new_uuid_v7;
use mct_msp::MspConnection;
use std::time::Duration;

fn echo_connection() -> Option<std::sync::Arc<MspConnection>> {
    let binary = locator::locate_muse_binary(None)?;
    let cwd = std::env::temp_dir();
    let config = mct_msp::ConnectConfig::for_binary(
        binary,
        cwd,
        vec![
            "serve".to_string(),
            "--provider".to_string(),
            "echo".to_string(),
            "--no-session-log".to_string(),
        ],
    );
    match MspConnection::connect(config) {
        Ok(conn) => Some(conn),
        Err(err) => {
            eprintln!("skipping echo integration test: spawn failed: {err:#}");
            None
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn echo_handshake_and_turn_shutdown_cleanly() {
    let Some(conn) = echo_connection() else {
        eprintln!("muse binary not found; skipping");
        return;
    };
    let info = conn.initialize().await.expect("initialize must succeed");
    assert_eq!(info.schema_version, 1);

    let session_id = new_uuid_v7();
    let workspace = std::env::temp_dir();
    conn.session_start(
        &session_id,
        &workspace,
        "promptUnmatched",
        None,
        serde_json::json!({}),
    )
    .await
    .expect("session/start must succeed");

    let (turn_id, _raw) = conn
        .turn_start(&session_id, "Reply with OK only.", Some("minimal"), None)
        .await
        .expect("turn/start must succeed");
    assert!(!turn_id.is_empty());

    // Drain notifications until the turn completes (bounded wait).
    let mut rx = conn.subscribe();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let mut completed = false;
    while std::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_secs(2), rx.recv()).await {
            Ok(Ok(note)) if note.method == "turn/completed" => {
                completed = true;
                break;
            }
            Ok(Ok(_)) => continue,
            Ok(Err(_)) => continue,
            Err(_) => {
                if completed {
                    break;
                }
            }
        }
    }

    conn.shutdown().await;
    // Give the OS a moment, then require the child to have exited so
    // no orphaned muse-bin process survives the test.
    for _ in 0..20 {
        if conn.try_wait_exited() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(conn.try_wait_exited(), "muse host must exit after shutdown");
    assert!(
        completed,
        "echo turn must reach turn/completed; stderr tail: {}",
        conn.stderr_tail()
    );
}
