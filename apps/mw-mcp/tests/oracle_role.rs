//! `mw-mcp` `oracle` 角色权限隔离、证据导出、报告导出路径校验与只读资源测试。

use mw_mcp::rpc::Server;
use mw_playtest::{McpRole, CMD_AUDIO_ANOMALIES, CMD_AUDIO_CUES};
use mw_telemetry::probe::Probe;
use mw_telemetry::{Extension, Telemetry};
use serde_json::{json, Value};
use std::sync::Arc;

struct OracleFakeHost;

impl Extension for OracleFakeHost {
    fn tools(&self) -> Value {
        let obj = json!({"type": "object", "properties": {}});
        Value::Array(
            [
                "agent.state",
                CMD_AUDIO_CUES,
                CMD_AUDIO_ANOMALIES,
                "oracle.status",
                "oracle.events",
                "oracle.shots",
                "oracle.bundle",
            ]
            .into_iter()
            .map(|n| json!({"name": n, "title": n, "inputSchema": obj, "readOnly": true}))
            .collect(),
        )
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
fn oracle_role_allows_readonly_evidence_export_and_hides_player_actions() {
    let dir = std::env::temp_dir().join(format!("mw-mcp-oracle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _probe = Probe::start_with_profile(
        Telemetry::new(8, 8),
        0,
        &dir,
        Some(Arc::new(OracleFakeHost)),
        "desktop",
        true,
        Some("authentic"),
    )
    .unwrap();
    std::env::set_var("MW_PROBE_DIR", &dir);

    let mut oracle = Server::with_role(McpRole::Oracle);
    let names = tool_names(&mut oracle);
    for allowed in [
        "mw_status",
        "mw_info",
        "mw_frame_stats",
        "mw_evidence",
        "mw_report_export",
        "mw_oracle_status",
        "mw_oracle_events",
        "mw_audio_anomalies",
    ] {
        assert!(
            names.iter().any(|n| n == allowed),
            "oracle 应暴露 {allowed}"
        );
    }
    for hidden in [
        "mw_launch",
        "mw_stop",
        "mw_read_report",
        "mw_agent_state",
        "mw_audio_cues",
    ] {
        assert!(
            !names.iter().any(|n| n == hidden),
            "oracle 不应暴露 {hidden}"
        );
    }
    assert_eq!(
        call_tool(&mut oracle, "mw_agent_state", json!({}))["isError"],
        true
    );
    assert_eq!(
        call_tool(&mut oracle, "mw_audio_cues", json!({}))["isError"],
        true
    );
    // oracle 不得通过 mw_read_report 读取本机任意文件（如含令牌的 endpoint.json）。
    let ep_path = dir.join("endpoint.json");
    assert_eq!(
        call_tool(&mut oracle, "mw_read_report", json!({"path": ep_path}))["isError"],
        true
    );
    assert_eq!(
        call_tool(&mut oracle, "mw_evidence", json!({}))["isError"],
        false
    );
    assert_eq!(
        call_tool(&mut oracle, "mw_report_export", json!({}))["isError"],
        false
    );
    assert_eq!(
        call_tool(
            &mut oracle,
            "mw_report_export",
            json!({"path": "../evil.json"})
        )["isError"],
        true
    );
    #[cfg(unix)]
    {
        let outside = std::env::temp_dir().join(format!("mw-mcp-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&outside);
        std::fs::create_dir_all(&outside).unwrap();
        let outside_file = outside.join("victim.json");
        std::fs::write(&outside_file, "{}").unwrap();
        let link_dir = dir.join("link-dir");
        let link_file = dir.join("link-file.json");
        std::os::unix::fs::symlink(&outside, &link_dir).unwrap();
        std::os::unix::fs::symlink(&outside_file, &link_file).unwrap();
        assert_eq!(
            call_tool(
                &mut oracle,
                "mw_report_export",
                json!({"path": "link-dir/escaped.json"})
            )["isError"],
            true
        );
        assert_eq!(
            call_tool(
                &mut oracle,
                "mw_report_export",
                json!({"path": "link-file.json"})
            )["isError"],
            true
        );
        assert!(!outside.join("escaped.json").exists());
        let _ = std::fs::remove_dir_all(&outside);
    }
    let o_res = oracle
        .handle(&json!({
            "jsonrpc": "2.0", "id": 5, "method": "resources/read",
            "params": {"uri": "mw://playtest/shots/manifest"}
        }))
        .0
        .unwrap();
    assert!(o_res["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("frame-000001.png"));
    let _ = std::fs::remove_dir_all(&dir);
}
