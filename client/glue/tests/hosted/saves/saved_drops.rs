//! 取过东西的箱子和丢在地上的物品，关掉服务再开原样回来。
use crate::{view, world, World};
use mw_net_glue::{window_cmd, Stepper, Window};
use mw_play::{Action, FROM_HELD};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

/// 整份移动 `count` 件：背包一侧是放进箱子，容器一侧是取出。
fn quick(region: Region, slot: u16, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind: KIND_QUICK,
        slot,
        slot2: 0,
        button: 0,
        count,
    }
}

fn on_the_ground(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).unwrap();
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    drops.map(|d| d.count).sum()
}

fn cobble_in_chest(b: &mut Stepper, at: BlockPos) -> u32 {
    let data = b.chest(at).unwrap().expect("那里是个箱子");
    b.game.install_remote_chest(at, &data).unwrap();
    let cobble = b.items.id("cobble").unwrap().0;
    let shared = b.game.chest_at(at).unwrap();
    let chest = shared.read().unwrap();
    chest.count_of(cobble)
}

#[test]
fn a_partly_emptied_chest_and_thrown_items_survive_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.set([-2, 0, 0], "base:chest").unwrap();
    b.beats(3).unwrap();
    let at = b.at(-2, 0, 0);
    let window = Window::Container([at.x, at.y, at.z]);
    b.hold("cobble", 5).unwrap();
    let put = quick(Region::Player, b.inv.selected as u16, 5);
    b.slots(window, &[put]).unwrap();
    b.until("圆石进箱", |b| b.count("cobble") == 0).unwrap();
    b.slots(window, &[quick(Region::Machine, 0, 4)]).unwrap();
    b.until("取出四块", |b| b.count("cobble") == 4).unwrap();

    b.hold("dirt", 10).unwrap();
    let aim = b.game.throw_aim();
    let throw = Action::Throw {
        from: FROM_HELD,
        count: 3,
        aim,
    };
    b.net.command(window_cmd(throw, aim).unwrap()).unwrap();
    b.settle().unwrap();
    b.until("丢到地上", |b| {
        (b.count("dirt"), on_the_ground(b, "dirt")) == (7, 3)
    })
    .unwrap();

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("背包与掉落", |b| {
        (b.count("cobble"), b.count("dirt"), on_the_ground(b, "dirt")) == (4, 7, 3)
    })
    .unwrap();
    assert_eq!(cobble_in_chest(&mut b, at), 1);
}

#[test]
fn a_stack_moved_to_another_slot_is_there_once_after_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.hold("dirt", 9).unwrap();
    let from = b.inv.selected;
    let dirt = b.inv.inv.get(from).unwrap();
    let to = (0..36).find(|&i| b.inv.inv.get(i).is_none()).unwrap();
    for slot in [from, to] {
        let click = SlotOp {
            kind: KIND_CLICK,
            ..quick(Region::Player, slot as u16, 0)
        };
        b.slots(Window::Inventory, &[click]).unwrap();
    }
    let moved = move |b: &Stepper| {
        (b.inv.inv.get(from), b.inv.inv.get(to), b.count("dirt")) == (None, Some(dirt), 9)
    };
    b.until("挪到新格", |b| moved(b)).unwrap();

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("读回新格", |b| moved(b)).unwrap();
    assert_eq!(b.inv.cursor.0, None);
}
