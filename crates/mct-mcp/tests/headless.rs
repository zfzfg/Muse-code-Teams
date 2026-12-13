use mct_core::{
    build_core, manager::HostPolicy, AppSettings, DelegationRegistry, OrchestratorService,
};
use mct_mcp::{tools::dispatch_tool, Scope, ToolContext};
use serde_json::{json, Value};
use std::sync::Arc;

async fn call(ctx: &ToolContext, name: &str, args: Value) -> Value {
    dispatch_tool(ctx, &Scope::External, name, &args)
        .await
        .unwrap()["structuredContent"]
        .clone()
}

#[tokio::test]
async fn restart_policy_and_failed_admission() {
    let dir = std::env::temp_dir().join(uuid::Uuid::now_v7().to_string());
    let open = || {
        let (manager, _, _) = build_core(AppSettings::default());
        manager
            .configure_host(HostPolicy {
                team_dir: Some(dir.clone()),
                pinned_model: Some("allowed".into()),
                restrict_workspace: true,
                close_after_turn: true,
            })
            .unwrap();
        let orchestrator = Arc::new(OrchestratorService::new(
            manager.clone(),
            Arc::new(DelegationRegistry::new()),
        ));
        ToolContext {
            manager,
            orchestrator,
        }
    };
    let first = open();
    let team = call(&first, "mct_create_team", json!({"workspace":dir})).await;
    drop(first);
    let ctx = open();
    let id = team["id"].as_str().unwrap();
    assert!(ctx.manager.get_team(id).is_some());
    for (args, code) in [
        (json!({"team_id":"missing","prompt":"x"}), "team_not_found"),
        (
            json!({"team_id":id,"model":"other","prompt":"x"}),
            "model_rejected",
        ),
        (
            json!({"team_id":id,"provider":"echo","prompt":"x"}),
            "model_rejected",
        ),
        (
            json!({"team_id":id,"workspace":dir.parent(),"prompt":"x"}),
            "workspace_rejected",
        ),
    ] {
        let error = call(&ctx, "mct_spawn_agent", args).await;
        assert_eq!(error["code"], code);
        assert_eq!(ctx.manager.active_count(), 0);
    }
    ctx.manager.drain();
    assert_eq!(
        call(&ctx, "mct_spawn_agent", json!({"team_id":id,"prompt":"x"})).await["code"],
        "draining"
    );
    std::fs::remove_file(dir.join(format!("{id}.json"))).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
