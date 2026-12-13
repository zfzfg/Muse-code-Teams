#![cfg(target_os = "linux")]

use mct_msp::{ConnectConfig, MspConnection};
use std::time::Duration;

// The wrapper exits gracefully on EOF while its child keeps running.
#[tokio::test]
async fn shutdown_reaps_wrapper_and_terminates_descendants() {
    let host = MspConnection::connect(ConnectConfig::for_binary(
        "/bin/sh".into(),
        std::env::temp_dir(),
        vec!["-c".into(), "sleep 30 & echo $! >&2; cat >/dev/null".into()],
    ))
    .unwrap();
    let pid = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(pid) = host.stderr_tail().trim().parse::<u32>() {
                break pid;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    host.shutdown().await;
    assert!(host.try_wait_exited());
    tokio::time::timeout(Duration::from_secs(3), async {
        while let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            if stat.contains(") Z ") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("host descendant still running");
}
