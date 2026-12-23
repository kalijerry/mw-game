//! 低饱食与极度饥饿的提示。联机局还没有这两条提示，补上后搬到 `client/glue/tests/hosted`。
mod kit;
use kit::settle_ground as settle;
#[allow(dead_code)]
mod common;
use common::cfg;
use mw_items::PlayerInv;
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;

#[test]
fn low_food_and_starvation_emit_notices_and_block_sprint() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.restore_hunger("standard 6");
    let sprint = FrameInput {
        sprint_pressed: true,
        ..FrameInput::default()
    };
    let out = g.frame_with(&sprint, 0.05, &mut s);
    assert!(!g.player().body.sprinting, "低饱食禁止疾跑");
    assert!(
        out.notices.iter().any(|n| n.contains("无法疾跑")),
        "应提示低饱食无法疾跑: {:?}",
        out.notices
    );

    g.restore_hunger("standard 0");
    let out = g.frame_with(&FrameInput::default(), 0.05, &mut s);
    assert!(
        out.notices.iter().any(|n| n.contains("极度饥饿")),
        "应提示极度饥饿: {:?}",
        out.notices
    );
}
