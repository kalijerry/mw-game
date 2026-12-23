//! 工厂类脚本共用：往箱子里放料、数箱子里的货、按游戏时间走。
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

/// 走过 `ms` 毫秒游戏时间。
pub fn run_ms(b: &mut Stepper, ms: usize) {
    b.beats(ms / 50).unwrap();
}

/// 把 `n` 个 `item` 整格移进 `pos` 的箱子（和界面里按住潜行点一下一样）。
pub fn fill(b: &mut Stepper, pos: BlockPos, item: &str, n: u32) {
    let before = held(b, pos, item);
    b.hold(item, n).unwrap();
    let id = b.items.id(item).unwrap();
    let slot = (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .unwrap_or_else(|| panic!("背包里没有 {item}"));
    let op = SlotOp {
        region: Region::Player,
        kind: KIND_QUICK,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count: n,
    };
    b.slots(Window::Container([pos.x, pos.y, pos.z]), &[op])
        .unwrap();
    assert_eq!(held(b, pos, item), before + n, "{item} 没有放进箱子");
}

/// 服务端此刻在 `pos` 的箱子里记着几个 `item`。
pub fn held(b: &mut Stepper, pos: BlockPos, item: &str) -> u32 {
    b.sync(pos).unwrap();
    let data = b.chest(pos).unwrap().expect("那里应是容器");
    b.game.install_remote_chest(pos, &data).unwrap();
    let id = b.items.id(item).unwrap().0;
    let chest = b.game.chest_at(pos).expect("那里应是箱子");
    let n = chest.read().unwrap().count_of(id);
    n
}
