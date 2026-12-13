//! Multi-agent integration test through `TeamManager` against the
//! real Muse CLI with the free `echo` provider. Skipped when no
//! Muse binary is locatable.

use mct_core::manager::SpawnAgentRequest;
use mct_core::models::AgentStatus;
use mct_core::{build_core, AppSettings};
use std::time::Duration;

fn init_test_history() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let path = std::env::temp_dir().join(format!(
            "mct-history-test-{}-{}.jsonl",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_file(&path);
        std::env::set_var("MCT_HISTORY_PATH", &path);
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn manager_runs_two_echo_workers_in_parallel() {
    if mct_msp::locator::locate_muse_binary(None).is_none() {
        eprintln!("muse binary not found; skipping");
        return;
    }
    init_test_history();
    let (manager, _shared, _events) = build_core(AppSettings::default());
    manager
        .configure_host(mct_core::manager::HostPolicy {
            close_after_turn: true,
            ..Default::default()
        })
        .unwrap();
    let workspace = std::env::temp_dir();

    let mut requests = Vec::new();
    for i in 0..2 {
        let mut req =
            SpawnAgentRequest::worker(format!("Reply with OK-{i} only."), workspace.clone());
        req.provider_override = Some("echo".to_string());
        req.reasoning_effort = Some("minimal".to_string());
        req.no_session_log = true;
        requests.push(req);
    }
    let mut agent_ids = Vec::new();
    for req in requests {
        let snap = manager.spawn_agent(req).await.expect("spawn echo worker");
        assert_eq!(snap.status, AgentStatus::Running);
        agent_ids.push(snap.agent_id);
    }
    assert_eq!(manager.list_agents(None).len(), 2);
    // Echo turns can finish before the second spawn returns, so the
    // live count is racy here; the post-wait count below is exact.
    assert!(manager.active_count() <= 2);

    let done = manager
        .wait_agents(&agent_ids, Duration::from_secs(60))
        .await
        .expect("both echo workers complete");
    for snap in &done {
        assert_eq!(
            snap.status,
            AgentStatus::Completed,
            "error: {:?}",
            snap.error
        );
        assert!(
            !snap.output.is_empty(),
            "echo output must be streamed into the snapshot"
        );
    }
    assert_eq!(manager.active_count(), 0);

    tokio::time::timeout(Duration::from_secs(10), async {
        while manager.serve_count() != 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("completed agents must release their hosts without shutdown_all");
    manager.shutdown_all().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn manager_rejects_meta_none_effort_before_spawn() {
    let (manager, _s, _e) = build_core(AppSettings::default());
    let mut req = SpawnAgentRequest::worker("hello", std::env::temp_dir());
    req.model_id = Some("muse-spark-1.3".to_string());
    req.provider_id = Some("meta".to_string());
    req.reasoning_effort = Some("none".to_string());
    let err = manager
        .spawn_agent(req)
        .await
        .expect_err("meta+none must be rejected");
    let text = format!("{err:#}");
    assert!(text.contains("none"), "unexpected error: {text}");
}
