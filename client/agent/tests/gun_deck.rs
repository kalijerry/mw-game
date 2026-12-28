//! 舰炮无头验收。场地、背包和船身准备完后，拼装、启动、上炮位和射击全走键鼠。

use mw_agent::{handle, OpenOptions, Session};
use mw_play::i18n::tr;
use serde_json::{json, Value};

fn shells(inv: &Value) -> u64 {
    inv["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|slot| slot["item"] == "shell_heavy_ap")
        .map(|slot| slot["count"].as_u64().unwrap())
        .sum()
}

fn flood(session: &Session) -> f32 {
    let ships = session.game.fleet_overview();
    let target = ships.iter().find(|v| v.pos[2] < -12.0);
    assert_eq!(ships.len(), 2, "两条船都要在场：{ships:?}");
    target.expect("没找到北面的靶船").flood_pct
}

#[test]
fn heavy_round_breaks_a_dry_hold_and_is_spent_once_across_restart() {
    let dir = std::env::temp_dir().join(format!("mw-agent-gun-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let opts = OpenOptions {
        creative: true,
        flat: true,
        dir: Some(dir.clone()),
        ..OpenOptions::default()
    };
    let mut session = Session::open(&opts).unwrap();
    let mut inventory = Vec::new();
    let mut fired = false;
    for line in include_str!("gun_deck.jsonl").lines().map(str::trim) {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let req = serde_json::from_str::<Value>(line).unwrap();
        if req["attack"] == true {
            assert_eq!(flood(&session), 0.0, "开炮前靶船应是干舱");
            fired = true;
        }
        let reply = handle(&mut session, &req);
        assert_eq!(reply["ok"], true, "请求 {line} 失败：{reply}");
        if req["cmd"] == "agent.inventory" {
            inventory.push(shells(&reply));
        }
        if req["cmd"] == "agent.quit" {
            assert_eq!(reply["saved"], true, "{reply}");
        }
    }
    let events = session.events.since(0);
    let mut last = 0;
    for key in ["enter", "loaded", "firing", "splash", "hit", "leave"] {
        let text = tr(&format!("play.gun.{key}"));
        let mut matching = events.iter().filter(|event| event.text == text);
        let event = matching
            .next()
            .unwrap_or_else(|| panic!("缺少{text}：{events:?}"));
        assert!(
            event.seq > last && matching.next().is_none(),
            "重复或乱序：{events:?}"
        );
        last = event.seq;
    }
    assert!(fired && flood(&session) > 0.0, "靶船没进水：{events:?}");
    assert_eq!(inventory, [3, 3, 2], "装填不扣，开火扣一发：{events:?}");
    drop(session);

    let mut restored = Session::open(&opts).unwrap();
    let after = handle(&mut restored, &json!({"cmd":"agent.inventory"}));
    assert_eq!(shells(&after), 2, "重开世界后弹药数量不符：{after}");
    drop(restored);
    std::fs::remove_dir_all(dir).unwrap();
}
