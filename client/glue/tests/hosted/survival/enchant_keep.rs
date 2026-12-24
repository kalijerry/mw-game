//! 铭刻数据和历练进度跟着存档、箱子和熔炉走（#3715）。
use super::enchant::earn;
use crate::{view, world, World};
use mw_items::ItemStack;
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

fn op(region: Region, kind: u8, slot: u16) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot,
        slot2: 0,
        button: 0,
        count: 1,
    }
}

/// 要一把带 `quick_hand:2` 的铁镐，返回它在背包里的格号。
fn inscribed(b: &mut Stepper) -> u16 {
    b.command("/give iron_pick 1 quick_hand:2".into(), |b| {
        b.count("iron_pick") == 1
    })
    .unwrap();
    slot_of_pick(b).expect("刚给的镐").0
}

fn slot_of_pick(b: &Stepper) -> Option<(u16, ItemStack)> {
    let pick = b.items.id("iron_pick").unwrap();
    (0..36).find_map(|i| {
        let stack = b.inv.inv.get(i).filter(|s| s.item == pick)?;
        Some((i as u16, stack))
    })
}

/// 背包里那把镐的疾手等级。
fn level(b: &Stepper) -> Option<u8> {
    let data = b.items.enchant_data(slot_of_pick(b)?.1).ok()??;
    let found = data.entries.iter().find(|e| e.id == "quick_hand")?;
    Some(found.level)
}

/// 空手拆掉脚边西侧第二格。
fn smash(b: &mut Stepper, at: BlockPos) {
    b.frame(FrameInput {
        slot_key: Some(8),
        ..Default::default()
    });
    b.aim([-1.5, 0.5, 0.5]);
    let mut frames = 0;
    while b.game.block(at) != Some(AIR) {
        assert!(frames < 4000, "拆不掉");
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        frames += 1;
    }
    b.settle().unwrap();
    b.beats(20).unwrap();
}

#[test]
fn xp_progress_survives_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    earn(&mut b, 1);
    let before = b.game.player_progress();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.beats_until("历练还在", 100, |b| b.game.player_progress() == before)
        .unwrap();
}

#[test]
fn a_broken_chest_hands_back_the_inscription_and_it_survives_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.set([-2, 0, 0], "base:chest").unwrap();
    b.beats(3).unwrap();
    let at = b.at(-2, 0, 0);
    let window = Window::Container([at.x, at.y, at.z]);
    let slot = inscribed(&mut b);
    b.slots(window, &[op(Region::Player, KIND_QUICK, slot)])
        .unwrap();
    b.until("镐进箱", |b| b.count("iron_pick") == 0).unwrap();
    smash(&mut b, at);
    b.beats_until("镐回来", 100, |b| level(b) == Some(2))
        .unwrap();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("铭刻还在", |b| level(b) == Some(2)).unwrap();
}

#[test]
fn a_broken_furnace_keeps_the_inscription_on_its_input() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set([-2, 0, 0], "base:furnace").unwrap();
    b.beats(3).unwrap();
    let at = b.at(-2, 0, 0);
    let window = Window::Furnace([at.x, at.y, at.z]);
    let slot = inscribed(b);
    let ops = [
        op(Region::Player, KIND_CLICK, slot),
        op(Region::Machine, KIND_CLICK, 0),
    ];
    b.slots(window, &ops).unwrap();
    b.until("镐进炉", |b| b.count("iron_pick") == 0).unwrap();
    smash(b, at);
    b.beats_until("镐回来", 100, |b| level(b) == Some(2))
        .unwrap();
}
