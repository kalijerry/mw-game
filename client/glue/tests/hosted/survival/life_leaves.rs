//! 树叶枯萎、剪刀完整采集与准星提示。
use super::life_campfire::aim_block;
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_player::{CellVec, Hit};
use mw_world::{MiningTool, ToolKind, AIR};

/// 背包和地上的某种物品合计。
fn total(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).expect(key);
    let loose = b.game.loose_items().filter(|d| d.item == id.0);
    b.count(key) + loose.map(|d| d.count).sum::<u32>()
}

#[test]
fn crosshair_hints_distinguish_clearable_and_shears_harvest() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = b.at(1, 0, 0);
    let hit = Some(Hit {
        cell: CellVec::new(at.x, at.y, at.z),
        normal: CellVec::Y,
        distance: 1.0,
    });
    let shears = MiningTool {
        kind: ToolKind::Shears,
        tier: 1,
        speed_pct: 600,
    };
    let axe = MiningTool {
        kind: ToolKind::Axe,
        tier: 3,
        speed_pct: 550,
    };
    let lines = |b: &mut Stepper, tool| {
        let info = b.game.look_info_held(hit, false, tool).unwrap();
        info.lines.join("\n")
    };
    for name in [
        "base:leaves",
        "base:leaves_birch",
        "base:grass_tuft",
        "base:tall_grass",
    ] {
        b.set([1, 0, 0], name).unwrap();
        let bare = lines(b, None);
        let with_axe = lines(b, Some(axe));
        let ok = lines(b, Some(shears));
        assert!(
            bare.contains("可清除") && bare.contains("剪刀"),
            "{name}: {bare}"
        );
        assert!(
            with_axe.contains("可清除") && with_axe.contains("剪刀"),
            "{name}: {with_axe}"
        );
        assert!(ok.contains("可完整采集"), "{name}: {ok}");
    }
    // 草皮土沿用铲的提示，不要求剪刀。
    b.set([1, 0, 0], "base:grass").unwrap();
    let grass_bare = lines(b, None);
    assert!(!grass_bare.contains("剪刀"), "{grass_bare}");
}

#[test]
fn shears_harvest_whole_plants_and_support_removal_cannot_bypass_shears() {
    let mut w = world(42);
    let b = &mut w.bench;
    b.hold("shears", 1).unwrap();
    // 剪刀完整采集草丛、高草、树叶与桦树叶，种属独立且不附带纤维。
    for key in ["grass_tuft", "tall_grass", "leaves", "leaves_birch"] {
        let name = format!("base:{key}");
        b.set([1, 0, 0], &name).unwrap();
        aim_block(b, [1, 0, 0]);
        b.dig([1, 0, 0]).unwrap();
        b.beats_until(key, 100, |b| total(b, key) >= 1).unwrap();
        // 拾取时掉落消失和背包更新不在同一拍到，等进了包再数。
        b.beats_until("进包", 100, |b| b.count(key) >= 1).unwrap();
        b.beats(20).unwrap();
        assert_eq!(total(b, key), 1, "{key}");
        assert_eq!(total(b, "fiber"), 0, "{key}");
        let item = b.items.id(key).unwrap();
        let block = b.block_id(&name);
        assert_eq!(b.game.bindings().block_of(item), Some(block), "{key}");
    }

    // 拆掉草丛下方的石头：不得掉出草丛本体，只能掉出纤维。
    b.set([1, 0, 0], "base:stone").unwrap();
    b.set([1, 1, 0], "base:grass_tuft").unwrap();
    b.beats(2).unwrap();
    b.set([1, 0, 0], "base:air").unwrap();
    let above = b.at(1, 1, 0);
    b.beats_until("草丛落空", 40, |b| b.game.block(above) == Some(AIR))
        .unwrap();
    b.beats_until("纤维", 40, |b| total(b, "fiber") >= 1)
        .unwrap();
    b.beats(20).unwrap();
    assert_eq!(total(b, "grass_tuft"), 1, "只有先前剪下的那一份");
    assert_eq!(total(b, "fiber"), 1);
}

#[test]
fn leaf_decay_runs_gradually_after_chopping_log_and_survives_save_reload() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(77);
    const LOG: [i32; 3] = [3, 4, 0];
    b.set(LOG, "base:log").unwrap();
    let origin = b.at(LOG[0], LOG[1], LOG[2]);
    let mut crown = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if (dx, dy, dz) != (0, 0, 0) {
                    b.set([LOG[0] + dx, LOG[1] + dy, LOG[2] + dz], "base:leaves")
                        .unwrap();
                    crown.push(origin.offset([dx, dy, dz]));
                }
            }
        }
    }
    let leaves = b.block_id("base:leaves");
    b.beats(1).unwrap();
    b.sync(origin).unwrap();
    assert!(crown.iter().all(|&p| b.game.block(p) == Some(leaves)));
    // 砍下原木后立即保存：树冠尚未清空，不掉树叶本体。
    b.set(LOG, "base:air").unwrap();
    b.beats(1).unwrap();
    b.sync(origin).unwrap();
    assert!(crown.iter().any(|&p| b.game.block(p) == Some(leaves)));
    assert_eq!(total(&b, "leaves"), 0);
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("树冠到手", |b| {
        crown.iter().all(|&p| b.game.block(p).is_some())
    })
    .unwrap();
    let mut saw_partial = false;
    for _ in 0..96 {
        b.beats(1).unwrap();
        b.sync(origin).unwrap();
        let left = crown
            .iter()
            .filter(|&&p| b.game.block(p) == Some(leaves))
            .count();
        saw_partial |= left > 0 && left < crown.len();
    }
    assert!(saw_partial, "读档后仍分批枯萎");
    b.until("树冠清空", |b| {
        crown.iter().all(|&p| b.game.block(p) == Some(AIR))
    })
    .unwrap();
    assert_eq!(total(&b, "leaves"), 0);
}
