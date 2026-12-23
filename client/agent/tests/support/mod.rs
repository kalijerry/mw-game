use super::ok;
use mw_agent::Session;
use serde_json::json;

/// 生成一只生物并在列表里找到它。
pub fn spawn_and_list(s: &mut Session) {
    let spawn = json!({"cmd": "agent.spawn_actor", "kind": "base:wanderer", "ahead": 3.0});
    let spawned = ok(s, spawn);
    let aid = spawned["id"].as_u64().unwrap();
    let actors = ok(s, json!({"cmd": "agent.actors", "radius": 16}));
    assert!(actors["actors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == aid));
}
