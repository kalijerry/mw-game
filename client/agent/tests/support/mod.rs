use super::ok;
use mw_agent::{handle, Session};
use serde_json::json;

/// 生成一只生物并在列表里找到它。本地宿主还没有这条指令，只有旧单机能生成。
pub fn spawn_and_list(s: &mut Session) {
    let spawn = json!({"cmd": "agent.spawn_actor", "kind": "base:wanderer", "ahead": 3.0});
    if std::env::var_os("MW_AGENT_CLASSIC").is_none() {
        assert_eq!(handle(s, &spawn)["ok"], json!(false));
        return;
    }
    let spawned = ok(s, spawn);
    let aid = spawned["id"].as_u64().unwrap();
    let actors = ok(s, json!({"cmd": "agent.actors", "radius": 16}));
    assert!(actors["actors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == aid));
}
