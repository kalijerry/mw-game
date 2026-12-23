//! 箱子：高档箱格数更多，格数和里面的东西经得起关掉服务再开。
use super::{view, world, World};
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

/// 三只箱子相对出生点的位置、方块名和格数。
const CHESTS: [([i32; 3], &str, usize); 3] = [
    ([-2, 0, -1], "base:chest", 27),
    ([-2, 0, 0], "base:chest_copper", 36),
    ([-2, 0, 1], "base:chest_iron", 54),
];

fn pos(b: &Stepper, rel: [i32; 3]) -> BlockPos {
    b.at(rel[0], rel[1], rel[2])
}

/// 向服务端要内容装进本机，返回（格数，泥土个数）。
fn contents(b: &mut Stepper, at: BlockPos) -> (usize, u32) {
    let data = b.chest(at).unwrap().expect("那里是个箱子");
    b.game.install_remote_chest(at, &data).unwrap();
    let dirt = b.items.id("dirt").unwrap().0;
    let shared = b.game.chest_at(at).unwrap();
    let chest = shared.read().unwrap();
    (chest.slots().len(), chest.count_of(dirt))
}

#[test]
fn bigger_chests_have_more_slots_and_keep_them_across_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2027);
    for (rel, name, slots) in CHESTS {
        b.set(rel, name).unwrap();
        let at = pos(&b, rel);
        b.hold("dirt", 7).unwrap();
        let quick = SlotOp {
            region: Region::Player,
            kind: KIND_QUICK,
            slot: b.inv.selected as u16,
            slot2: 0,
            button: 0,
            count: 7,
        };
        assert_eq!(contents(&mut b, at), (slots, 0), "{name}");
        b.slots(Window::Container([at.x, at.y, at.z]), &[quick])
            .unwrap();
        b.until("背包空了", |b| b.count("dirt") == 0).unwrap();
        assert_eq!(contents(&mut b, at), (slots, 7), "{name}");
    }

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    for (rel, name, slots) in CHESTS {
        let at = pos(&b, rel);
        b.until("区块", |b| b.game.block(at).is_some()).unwrap();
        assert_eq!(contents(&mut b, at), (slots, 7), "{name} 重开后");
    }
}
