//! 刚拆掉东西、世界还没走下一拍就存盘：接着玩或重开，都一件不少、一件不多。
use crate::{creative, view, world, World};
use mw_factory_host::MachineWindow;
use mw_mod_containers::Containers;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;
use std::path::Path;

const ORE: &str = "copper_ore";
/// 机器窗口命令：放进输入口。
const INSERT: u8 = 0;
/// 箱子经两节管线供粉碎机，自西向东。
const LINE: [([i32; 3], &str); 4] = [
    ([-2, 0, -2], "base:chest"),
    ([-1, 0, -2], "base:pipe_t0"),
    ([0, 0, -2], "base:pipe_t0"),
    ([1, 0, -2], "base:crusher"),
];

fn pos(b: &Stepper, rel: [i32; 3]) -> BlockPos {
    b.at(rel[0], rel[1], rel[2])
}

/// 准星对准 `rel` 那格实际形状的中心（管子很细）。
fn aim_at(b: &mut Stepper, rel: [i32; 3]) {
    let p = pos(b, rel);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
}

fn in_chest(b: &mut Stepper, at: BlockPos) -> u32 {
    let Some(data) = b.chest(at).unwrap() else {
        return 0;
    };
    let all = Containers::decode(&data, b.items.clone()).unwrap();
    let Some(chest) = all.get([at.x, at.y, at.z]) else {
        return 0;
    };
    let slots = chest.keyed().into_iter().flatten();
    slots.filter(|(k, _)| k.item == ORE).map(|(_, n)| n).sum()
}

fn in_machine(b: &mut Stepper, at: BlockPos) -> u32 {
    let Some(data) = b.machine(at).unwrap() else {
        return 0;
    };
    let window = MachineWindow::decode(&data);
    let inputs = window.map(|w| w.inputs).unwrap_or_default();
    let ore = inputs.iter().filter(|(k, _)| k == ORE);
    ore.map(|(_, n)| *n).sum()
}

/// 身上和地上的矿。
fn loose_ore(b: &Stepper) -> u32 {
    let id = b.items.id(ORE).unwrap();
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    b.count(ORE) + drops.map(|d| d.count).sum::<u32>()
}

/// 拆掉第 `victim` 格就存盘，返回接着玩或重开后一共剩多少矿。
fn ore_left(victim: usize, reopen: bool) -> u32 {
    let World {
        bench: b,
        dir,
        _tmp,
    } = world(7);
    ore_left_in(b, &dir, victim, reopen)
}

/// 同上，线建在 `b` 此刻所在的维度。
pub(super) fn ore_left_in(mut b: Stepper, dir: &Path, victim: usize, reopen: bool) -> u32 {
    let dim = b.game.active_dimension().as_str().to_owned();
    for (rel, name) in LINE {
        b.set(rel, name).unwrap();
    }
    b.beats(3).unwrap();
    let (chest, crusher) = (pos(&b, LINE[0].0), pos(&b, LINE[3].0));
    b.hold("iron_pick", 1).unwrap();
    let pick_slot = b.inv.selected;
    b.hold(ORE, 20).unwrap();
    let put = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: b.inv.selected as u16,
        slot2: 0,
        button: 0,
        count: 20,
    };
    b.slots(Window::Container([chest.x, chest.y, chest.z]), &[put])
        .unwrap();
    b.until("矿进箱", |b| b.count(ORE) == 0).unwrap();
    b.beats_until("货上路", 200, |b| in_chest(b, chest) < 20)
        .unwrap();
    b.frame(mw_player::FrameInput {
        slot_key: Some(pick_slot),
        ..Default::default()
    });
    b.settle().unwrap();

    let rel = LINE[victim].0;
    aim_at(&mut b, rel);
    b.dig(rel).unwrap();
    // 连存两次：第二次不能再结算一遍。
    b.net.save(dir).unwrap();
    b.net.save(dir).unwrap();
    if reopen {
        b.close(dir).unwrap();
        b = Stepper::open(dir, view()).unwrap();
        b.until("区块", |b| {
            b.game.active_dimension().as_str() == dim && b.game.block(crusher).is_some()
        })
        .unwrap();
    }
    b.beats(200).unwrap();
    b.sync(chest).unwrap();
    in_chest(&mut b, chest) + in_machine(&mut b, crusher) + loose_ore(&b)
}

#[test]
fn a_chest_broken_right_before_a_save_loses_nothing() {
    assert_eq!([ore_left(0, false), ore_left(0, true)], [20, 20]);
}

#[test]
fn a_pipe_broken_right_before_a_save_loses_nothing() {
    assert_eq!([ore_left(1, false), ore_left(1, true)], [20, 20]);
}

#[test]
fn a_machine_broken_right_before_a_save_loses_nothing() {
    assert_eq!([ore_left(3, false), ore_left(3, true)], [20, 20]);
}

#[test]
fn breaking_without_survival_rules_gives_nothing_back() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let rel = [-2, 0, 0];
    b.set(rel, "base:crusher").unwrap();
    b.beats(3).unwrap();
    let at = pos(&b, rel);
    b.hold(ORE, 20).unwrap();
    b.net.factory([at.x, at.y, at.z], INSERT, ORE, 20);
    b.until("料进了机器", |b| b.count(ORE) == 0).unwrap();
    assert_eq!(in_machine(&mut b, at), 20);
    creative(&mut b);
    aim_at(&mut b, rel);
    b.dig(rel).unwrap();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("区块", |b| b.game.block(at).is_some()).unwrap();
    b.beats(40).unwrap();
    b.sync(at).unwrap();
    assert_eq!(loose_ore(&b), 0);
}
