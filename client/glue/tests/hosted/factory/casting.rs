//! 砂床：要有篝火和料才开得了炉，铸成才扣料发货，没铸成一份不少，手艺和槽存得住。
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::casting::rules::{Alloy, Pour, Stop};
use mw_play::casting::{CastingBlock, CastingEdit};
use mw_play::Survival;
use mw_player::FrameInput;
use mw_world::BlockPos;

const BED: [i32; 3] = [1, 0, -1];
const FIRE: [i32; 3] = [2, 0, -1];

fn bed_pos(b: &Stepper) -> BlockPos {
    b.at(BED[0], BED[1], BED[2])
}

/// 砂床和旁边的篝火。
fn set_up(b: &mut Stepper) -> BlockPos {
    b.set(BED, "base:casting_bed").unwrap();
    b.set(FIRE, "base:campfire_tin").unwrap();
    bed_pos(b)
}

/// 开一炉，等服务端办完。
fn pour(b: &mut Stepper, at: BlockPos) -> Result<Pour, CastingBlock> {
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b.game.pour_casting(at, &mut s);
    b.frame(FrameInput::default());
    b.sync(at).unwrap();
    out
}

fn until_count(b: &mut Stepper, key: &str, n: u32) {
    b.until(&format!("{key} 剩 {n}"), |b| b.count(key) == n)
        .unwrap();
}

/// 能一锅浇满三件工具的槽。
fn carve(b: &mut Stepper, at: BlockPos) {
    let lines = [
        ((1, 8), (16, 8)),
        ((9, 5), (9, 7)),
        ((16, 5), (16, 7)),
        ((12, 9), (12, 10)),
    ];
    for ((x0, y0), (x1, y1)) in lines {
        for y in y0..=y1 {
            for x in x0..=x1 {
                b.game.edit_casting(at, CastingEdit::Dig((x, y), true));
            }
        }
    }
}

/// 备料、挖好槽、铸成一炉工具。
fn cast_tools(b: &mut Stepper) -> BlockPos {
    let at = set_up(b);
    b.hold("copper_ingot", 16).unwrap();
    b.hold("tin_ore", 4).unwrap();
    carve(b, at);
    b.game.edit_casting(at, CastingEdit::Tin(1));
    assert!(pour(b, at).unwrap().done());
    until_count(b, "copper_ingot", 8);
    at
}

#[test]
fn a_full_pour_pays_once_and_a_bad_one_costs_nothing() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set(BED, "base:casting_bed").unwrap();
    let at = bed_pos(b);
    assert_eq!(pour(b, at), Err(CastingBlock::NoFire), "没有火");
    b.set(FIRE, "base:campfire_tin").unwrap();
    assert_eq!(pour(b, at), Err(CastingBlock::NoMetal));
    b.hold("copper_ingot", 16).unwrap();
    b.hold("tin_ore", 4).unwrap();

    let p = pour(b, at).unwrap();
    assert_eq!(p.flow.stop, Stop::Spread);
    assert!(!p.done(), "没挖槽");
    carve(b, at);
    b.game.edit_casting(at, CastingEdit::Tin(3));
    assert_eq!(pour(b, at).unwrap().alloy, Alloy::Brittle);
    assert_eq!(b.count("copper_ingot"), 16, "回炉不扣料");
    assert!(!b.game.casting_learned(0));

    b.game.edit_casting(at, CastingEdit::Tin(1));
    assert!(pour(b, at).unwrap().done());
    until_count(b, "copper_ingot", 8);
    until_count(b, "tin_ore", 3);
    for tool in ["bronze_axe", "bronze_pick", "bronze_shovel"] {
        until_count(b, tool, 1);
    }
}

#[test]
fn the_bed_and_the_craft_survive_a_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let at = cast_tools(&mut b);
    assert!(b.game.edit_casting(at, CastingEdit::Smooth));
    assert!(b.game.edit_casting(at, CastingEdit::Recall));
    let kept = b.game.casting_bed(at);
    b.game.close_casting(at);
    b.frame(FrameInput::default());
    b.sync(at).unwrap();
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    until_count(&mut b, "copper_ingot", 8);
    let seen = b.net.beds;
    b.net.query_machine([at.x, at.y, at.z]);
    b.until("砂床窗口", |b| b.net.beds > seen).unwrap();
    assert_eq!(b.game.casting_bed(at), kept);
    assert!(b.game.casting_learned(0) && !b.game.casting_learned(1));
    assert!(pour(&mut b, at).unwrap().done());
    until_count(&mut b, "copper_ingot", 0);
}

/// 锭模：八份铜出八块青铜锭，不用任何机器。
#[test]
fn the_ingot_mold_casts_eight_bronze_ingots() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let at = set_up(b);
    b.hold("copper_ingot", 8).unwrap();
    b.hold("tin_ore", 1).unwrap();
    b.game.edit_casting(at, CastingEdit::Layout(2));
    for x in 1..=20 {
        b.game.edit_casting(at, CastingEdit::Dig((x, 8), true));
    }
    for x in [5, 10, 15, 20] {
        for y in [6, 7, 9, 10] {
            b.game.edit_casting(at, CastingEdit::Dig((x, y), true));
        }
    }
    b.game.edit_casting(at, CastingEdit::Tin(1));
    assert!(pour(b, at).unwrap().done());
    until_count(b, "ingot_bronze", 8);
}

#[test]
fn a_replaced_bed_is_flat_but_the_craft_is_remembered() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let at = cast_tools(&mut b);
    b.game.close_casting(at);
    b.frame(FrameInput::default());
    b.sync(at).unwrap();
    b.set(BED, "base:air").unwrap();
    b.set(BED, "base:casting_bed").unwrap();
    b.sync(at).unwrap();
    b.close(&dir).unwrap();

    // 重开后本机什么都不记得，看到的就是服务端那张。
    let mut b = Stepper::open(&dir, view()).unwrap();
    let seen = b.net.beds;
    b.net.query_machine([at.x, at.y, at.z]);
    b.until("砂床窗口", |b| b.net.beds > seen).unwrap();
    assert_eq!(b.game.casting_bed(at).cut().count(), 0);
    assert!(b.game.edit_casting(at, CastingEdit::Recall), "手艺还记得");
}
