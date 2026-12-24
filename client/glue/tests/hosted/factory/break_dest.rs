//! 机器经管线往箱子送货，货在路上时挖掉箱子并立刻存档：机器、管线和地上的货一件不少、不多。
//! 反方向（箱子供机器）见 `saves/break_before_save.rs`。
use super::machine_kit::{order, window, CONFIGURE, INSERT};
use crate::kit::{held, run_ms};
use crate::{view, world, World};
use mw_net_glue::Stepper;

const CRUSHER: [i32; 3] = [0, 2, 2];
const PIPES: [[i32; 3]; 2] = [[1, 2, 2], [2, 2, 2]];
const CHEST: [i32; 3] = [3, 2, 2];
const DUST: &str = "copper_dust";

/// 准星对准 `rel` 那格实际形状的中心（管子很细）后挖掉。
fn dig_at(b: &mut Stepper, rel: [i32; 3]) {
    let p = b.at(rel[0], rel[1], rel[2]);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
    b.dig(rel).unwrap();
}

/// 身上和地上的粉。
fn loose_dust(b: &Stepper) -> u32 {
    let id = b.items.id(DUST).unwrap().0;
    let drops = b.game.loose_items().filter(|d| d.item == id);
    b.count(DUST) + drops.map(|d| d.count).sum::<u32>()
}

fn total_after_breaking(reopen: bool) {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    b.set(CRUSHER, "base:crusher").unwrap();
    for p in PIPES {
        b.set(p, "base:pipe_t0").unwrap();
    }
    b.set(CHEST, "base:chest").unwrap();
    b.set([0, 2, 3], "base:wind_hub").unwrap();
    b.beats(5).unwrap();
    for p in PIPES {
        let cell = b.at(p[0], p[1], p[2]);
        order(&mut b, cell, CONFIGURE, "arrow:0", 1);
    }
    let crusher = b.at(CRUSHER[0], CRUSHER[1], CRUSHER[2]);
    let chest = b.at(CHEST[0], CHEST[1], CHEST[2]);
    b.hold("iron_pick", 1).unwrap();
    let pick = b.inv.selected;
    b.hold("copper_ore", 20).unwrap();
    order(&mut b, crusher, INSERT, "copper_ore", 20);
    let mut waited = 0;
    while held(&mut b, chest, DUST) == 0 {
        assert!(waited < 120, "货没有送到箱子");
        run_ms(&mut b, 500);
        waited += 1;
    }
    b.frame(mw_player::FrameInput {
        slot_key: Some(pick),
        ..Default::default()
    });
    b.settle().unwrap();
    dig_at(&mut b, CHEST);
    b.net.save(&dir).unwrap();
    b.net.save(&dir).unwrap();
    if reopen {
        b.close(&dir).unwrap();
        b = Stepper::open(&dir, view()).unwrap();
        b.until("区块", |b| b.game.block(crusher).is_some())
            .unwrap();
    }
    run_ms(&mut b, 120_000);
    // 管里还有的货随管线挖出来。
    for p in PIPES {
        dig_at(&mut b, p);
    }
    b.beats(40).unwrap();
    b.sync(crusher).unwrap();
    let machine = window(&mut b, crusher);
    let ore: u32 = machine
        .inputs
        .iter()
        .filter(|(k, _)| k == "copper_ore")
        .map(|(_, n)| *n)
        .sum();
    let made: u32 = machine
        .outputs
        .iter()
        .filter(|(k, _)| k == DUST)
        .map(|(_, n)| *n)
        .sum();
    assert_eq!(ore, 0, "二十件矿应当都磨完");
    // 粉碎机每批 2 矿出 3 粉，20 矿共 30 粉。
    assert_eq!(made + loose_dust(&b), 30, "重开：{reopen}");
}

#[test]
fn breaking_the_receiving_chest_right_before_a_save_keeps_every_item() {
    total_after_breaking(false);
    total_after_breaking(true);
}
