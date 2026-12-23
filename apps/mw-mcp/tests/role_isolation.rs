//! `mw-mcp` 角色隔离、`mw_batch` 递归白名单与只读资源测试。

use mw_mcp::rpc::Server;
use mw_playtest::{McpRole, CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES};
use mw_telemetry::probe::Probe;
use mw_telemetry::{Extension, Telemetry};
use serde_json::{json, Value};
use std::sync::Arc;

const FAKE_TOOLS: &[&str] = &[
    "agent.state",
    "agent.ego_state",
    "agent.inventory",
    "agent.look_delta",
    "agent.hold",
    "agent.wait",
    "agent.widget_act",
    "agent.drag",
    "agent.interact",
    "agent.window",
    "agent.events",
    "agent.key",
    "agent.mouse",
    "agent.text",
    "agent.screenshot",
    "agent.ui",
    "agent.frames",
    "agent.save",
    "agent.quit",
    "agent.think_pause",
    "agent.command",
    "agent.set_blocks",
    "agent.blocks",
    "agent.find",
    "agent.actors",
    "agent.drops",
    "agent.look",
    CMD_AUDIO_CUES,
    CMD_AUDIO_ANOMALIES,
    "oracle.status",
    "oracle.events",
    "oracle.shots",
    "oracle.bundle",
];

const PLAYER_HIDDEN: &[&str] = &[
    "mw_launch",
    "mw_stop",
    "mw_targets",
    "mw_select",
    "mw_info",
    "mw_frame_stats",
    "mw_frames",
    "mw_spans",
    "mw_hitches",
    "mw_threads",
    "mw_counters",
    "mw_logs",
    "mw_hotspots",
    "mw_diagnose",
    "mw_report",
    "mw_trace",
    "mw_read_report",
    "mw_evidence",
    "mw_report_export",
    "mw_oracle_status",
    "mw_oracle_events",
    "mw_audio_anomalies",
    "mw_agent_command",
    "mw_agent_set_blocks",
    "mw_agent_blocks",
    "mw_agent_find",
    "mw_agent_actors",
    "mw_agent_drops",
    "mw_agent_look",
    "mw_agent_interact",
];

const PLAYER_ALLOWED: &[&str] = &[
    "mw_batch",
    "mw_agent_state",
    "mw_agent_inventory",
    "mw_agent_look_delta",
    "mw_agent_hold",
    "mw_agent_wait",
    "mw_agent_widget_act",
    "mw_agent_drag",
    "mw_agent_window",
    "mw_agent_events",
    "mw_agent_key",
    "mw_agent_mouse",
    "mw_agent_text",
    "mw_agent_screenshot",
    "mw_agent_ui",
    "mw_agent_frames",
    "mw_agent_save",
    "mw_agent_quit",
    "mw_agent_think_pause",
    "mw_audio_cues",
];

struct FullFakeHost;

impl Extension for FullFakeHost {
    fn tools(&self) -> Value {
        let obj = json!({"type": "object", "properties": {}});
        let list = FAKE_TOOLS
            .iter()
            .map(|n| json!({"name": n, "title": n, "inputSchema": obj, "readOnly": true}))
            .collect();
        Value::Array(list)
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        Some(match cmd {
            "oracle.shots" => json!({"ok": true, "shots": [{"file": "frame-000001.png"}]}),
            "oracle.bundle" => json!({"ok": true, "bundle_dir": "bundles/test"}),
            _ => json!({"ok": true, "cmd": cmd}),
        })
    }
}

fn tool_names(server: &mut Server) -> Vec<String> {
    let (reply, _) = server.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    reply.unwrap()["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str().map(String::from))
        .collect()
}

fn call_tool(server: &mut Server, name: &str, args: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": name, "arguments": args}
    });
    server.handle(&req).0.unwrap()["result"].clone()
}

#[test]
fn player_and_oracle_role_isolation_and_resources() {
    let dir_dev = std::env::temp_dir().join(format!("mw-mcp-p-dev-{}", std::process::id()));
    let dir_auth = std::env::temp_dir().join(format!("mw-mcp-p-auth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir_dev);
    let _ = std::fs::remove_dir_all(&dir_auth);

    let host = Some(Arc::new(FullFakeHost) as Arc<dyn Extension>);
    let _dev_probe = Probe::start_with_profile(
        Telemetry::new(8, 8),
        0,
        &dir_dev,
        host.clone(),
        "desktop",
        true,
        Some("dev"),
    )
    .unwrap();
    let _auth_probe = Probe::start_with_profile(
        Telemetry::new(8, 8),
        0,
        &dir_auth,
        host,
        "desktop",
        true,
        Some("authentic"),
    )
    .unwrap();

    let mut player = Server::with_role(McpRole::Player);
    std::env::set_var("MW_PROBE_DIR", &dir_dev);
    assert_eq!(tool_names(&mut player), vec!["mw_batch"]);
    for denied in [
        "mw_launch",
        "mw_info",
        "mw_evidence",
        "mw_report_export",
        "mw_agent_state",
    ] {
        assert_eq!(
            call_tool(&mut player, denied, json!({}))["isError"],
            true,
            "{denied}"
        );
    }
    let batch_dev = call_tool(
        &mut player,
        "mw_batch",
        json!({
            "stop_on_error": false,
            "steps": [
                {"tool": "mw_launch", "args": {"target": "desktop"}},
                {"tool": "mw_oracle_status"},
                {"tool": "mw_audio_anomalies"},
                {"tool": "mw_agent_command", "args": {"text": "/give 1"}},
                {"tool": "mw_agent_state"}
            ]
        }),
    );
    let bval: Value =
        serde_json::from_str(batch_dev["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(bval["ok"], false);
    assert!(bval["results"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["ok"] == false));

    std::env::set_var("MW_PROBE_DIR", &dir_auth);
    let names = tool_names(&mut player);
    for h in PLAYER_HIDDEN {
        assert!(!names.iter().any(|n| n == h), "player 不应暴露 {h}");
    }
    for a in PLAYER_ALLOWED {
        assert!(names.iter().any(|n| n == a), "player 应暴露 {a}");
    }
    for (name, err) in [
        ("mw_agent_state", false),
        ("mw_audio_cues", false),
        ("mw_oracle_status", true),
        ("mw_audio_anomalies", true),
    ] {
        assert_eq!(
            call_tool(&mut player, name, json!({}))["isError"],
            err,
            "{name}"
        );
    }

    let (rl, _) = player.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "resources/list"}));
    let rl_val = rl.unwrap();
    let uris: Vec<&str> = rl_val["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["uri"].as_str())
        .collect();
    assert!(
        uris.contains(&"mw://playtest/missions") && !uris.contains(&"mw://playtest/shots/manifest")
    );
    let denied = player
        .handle(&json!({
            "jsonrpc": "2.0", "id": 4, "method": "resources/read",
            "params": {"uri": "mw://playtest/shots/manifest"}
        }))
        .0
        .unwrap();
    assert!(denied.get("error").is_some());

    let _ = std::fs::remove_dir_all(&dir_dev);
    let _ = std::fs::remove_dir_all(&dir_auth);
}
