//! 箱子里的整堆进出和读数，走联机的同一套命令与查询。
use mw_items::ItemStack;
use mw_net_glue::{Stepper, Window};
use mw_play::LockWindow;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

fn quick(b: &mut Stepper, pos: BlockPos, region: Region, slot: usize, count: u32) {
    let op = SlotOp {
        region,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count,
    };
    b.slots(Window::Container([pos.x, pos.y, pos.z]), &[op])
        .unwrap();
}

/// 把背包里所有 `key` 整堆移进箱子。
pub(super) fn stash(b: &mut Stepper, pos: BlockPos, key: &str) {
    let item = b.items.id(key).expect(key);
    let held = |b: &Stepper, i| b.inv.inv.get(i).filter(|s| s.item == item);
    while let Some(i) = (0..b.inv.inv.len()).find(|&i| held(b, i).is_some()) {
        let count = held(b, i).unwrap().count;
        quick(b, pos, Region::Player, i, count);
        b.until("移进箱子", |b| held(b, i).is_none()).unwrap();
    }
}

/// 向服务端要一次箱子内容，装进画面这边。
pub(super) fn look_in(b: &mut Stepper, pos: BlockPos) {
    let data = b.chest(pos).unwrap().expect("容器");
    let (_, data) = LockWindow::window(&data).unwrap();
    b.game.install_looked_box(pos, data);
}

/// 箱子里某种物品的总数。
pub(super) fn stored(b: &mut Stepper, pos: BlockPos, key: &str) -> u32 {
    look_in(b, pos);
    let item = b.items.id(key).expect(key);
    let chest = b.game.chest_at(pos).expect("箱子");
    let chest = chest.read().unwrap();
    chest.count_of(item.0)
}

/// 从放着 `key` 的那一格取回 `count` 件。
pub(super) fn take(b: &mut Stepper, pos: BlockPos, key: &str, count: u32) {
    look_in(b, pos);
    let item = b.items.id(key).expect(key);
    let slot = {
        let chest = b.game.chest_at(pos).expect("箱子");
        let chest = chest.read().unwrap();
        let has = |s: &Option<ItemStack>| s.is_some_and(|s| s.item == item);
        let found = chest.slots().iter().position(has);
        found.expect(key)
    };
    quick(b, pos, Region::Machine, slot, count);
}
