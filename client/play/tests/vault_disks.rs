#![cfg(feature = "vault")]
use mw_items::PlayerInv;
use mw_play::default_items;
use mw_play::{disk_stack, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn aim_down(g: &mut VoxelGame, s: &mut Survival) -> BlockPos {
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, s);
    // 先让周围区块流入。
    for _ in 0..100 {
        g.frame_with(&FrameInput::default(), 0.016, s);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 0..400 {
        let out = g.frame_with(&FrameInput::default(), 0.016, s);
        let cell = out
            .target
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        if let Some(p) = cell.filter(|&p| g.block(p).is_some()) {
            return p;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("没有瞄准到方块");
}

fn use_once(g: &mut VoxelGame, s: &mut Survival) -> Vec<String> {
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, s).notices
}

// 存取盘、带内容拆装、区域封存盘和扳手开关超量销毁已由服务端与本地服务的用例覆盖。
// 这里只留新版还没有的一条：手持盘右键盘架直接插入。

#[test]
fn right_clicking_a_rack_with_a_disk_puts_it_in() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_down(&mut g, &mut s);
    let rack = g.registry().lookup("base:vault_rack").unwrap();
    g.set_block(at, rack);
    let disk = mw_play::disk_for("vault_disk_2").unwrap();
    *s.inv.inv.slot_mut(0) = Some(disk_stack(&items, &disk).unwrap());
    assert_eq!(use_once(&mut g, &mut s), ["盘已插入"]);
    assert!(s.inv.held().is_none(), "手上的盘用掉了");
    assert!(g.vault().unwrap().racks().disk(at, 0).is_some());
}
