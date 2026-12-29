//! 舰炮无头验收。场地、背包和船身准备完后，拼装、启动、上炮位和射击全走键鼠。

use mw_agent::{handle, OpenOptions, Session};
use mw_play::{i18n::tr, FleetEntryView};
use mw_world::{BlockPos, BlockRegistry};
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

fn target(session: &Session) -> FleetEntryView {
    let ships = session.game.fleet_overview();
    let target = ships.iter().find(|v| v.pos[2] < -12.0);
    assert_eq!(ships.len(), 2, "两条船都要在场：{ships:?}");
    *target.expect("没找到北面的靶船")
}

#[test]
fn heavy_round_breaks_a_dry_hold_and_is_spent_once_across_restart() {
    replay(None);
}

#[test]
fn armored_target_records_armor_damage_after_a_key_mouse_shot() {
    replay(Some("iron_hull_welded"));
}

fn replay(plate: Option<&str>) {
    let dir = std::env::temp_dir().join(format!(
        "mw-agent-gun-{}-{}",
        std::process::id(),
        plate.unwrap_or("planks")
    ));
    std::fs::create_dir(&dir).unwrap();
    let opts = OpenOptions {
        creative: true,
        flat: true,
        dir: Some(dir.clone()),
        ..OpenOptions::default()
    };
    let mut session = Session::open(&opts).unwrap();
    let mut inventory = Vec::new();
    let mut fired_at = None;
    for line in include_str!("gun_deck.jsonl").lines().map(str::trim) {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let mut req = serde_json::from_str::<Value>(line).unwrap();
        let is_target_wall = req["cmd"] == "agent.set_blocks" && req["min"] == json!([-2, 66, -20]);
        if let Some(plate) = plate.filter(|_| is_target_wall) {
            // 连同迎弹面下方的一排底板一并装甲，仍沿用同一艘靶船的外形。
            req["min"][1] = json!(65);
            req["block"] = json!(plate);
        }
        if req["attack"] == true {
            let target = target(&session);
            assert_eq!(target.flood_pct, 0.0, "开炮前靶船应是干舱");
            let key = session
                .game
                .vehicles()
                .into_iter()
                .find(|key| key.0 == target.id)
                .expect("找不到靶船的附着空间");
            if let Some(plate) = plate {
                let plate = session
                    .game
                    .registry()
                    .lookup(&format!("base:{plate}"))
                    .expect("靶船装甲方块没有登记");
                // 面中央的世界格是 (0, 66, -20)，核心在 (0, 68, -22)。
                let face = BlockPos::new(0, -2, 2);
                assert_eq!(session.game.space_block(key, face), Some(plate));
                assert_eq!(session.game.hull_damage(key), (0, 0), "开炮前装甲应完好");
            }
            fired_at = Some(key);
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
    let has_fx = |tag: &str| {
        events
            .iter()
            .any(|event| event.kind == "fx" && event.text.starts_with(tag))
    };
    assert!(
        has_fx("naval_muzzle_heavy"),
        "缺少重炮炮口火光事件：{events:?}"
    );
    assert!(has_fx("naval_water_column"), "缺少水柱事件：{events:?}");
    assert!(has_fx("naval_hull_hit"), "缺少命中船体事件：{events:?}");
    if plate.is_some() {
        assert!(has_fx("naval_armor_spark"), "缺少装甲火花事件：{events:?}");
    } else {
        assert!(has_fx("naval_flood_rush"), "缺少舱室涌水事件：{events:?}");
    }
    let key = fired_at.expect("脚本没有开火");
    let target = target(&session);
    let damage = session.game.hull_damage(key);
    assert_eq!(target.id, key.0, "验收应检查同一艘靶船");
    if plate.is_some() {
        assert_ne!(damage, (0, 0), "北侧靶船没有收到装甲损伤：{events:?}");
    } else {
        assert!(target.flood_pct > 0.0, "靶船没进水：{events:?}");
    }
    assert_eq!(inventory, [3, 3, 2], "装填不扣，开火扣一发：{events:?}");
    drop(session);

    let mut restored = Session::open(&opts).unwrap();
    let after = handle(&mut restored, &json!({"cmd":"agent.inventory"}));
    assert_eq!(shells(&after), 2, "重开世界后弹药数量不符：{after}");
    if plate.is_some() {
        assert_eq!(restored.game.hull_damage(key), damage, "装甲伤损应随船存档");
    }
    drop(restored);
    std::fs::remove_dir_all(dir).unwrap();
}
