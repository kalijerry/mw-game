//! 低饱食提示和创造模式补满饱食。联机局还没有这两条，补上后搬到 `client/glue/tests/hosted`。
mod kit;
use kit::settle_ground as settle;
#[allow(dead_code)]
mod common;
use common::cfg;
use mw_items::PlayerInv;
use mw_play::default_items;
use mw_play::{DamageSource, Mode, Survival, VoxelGame};
use mw_player::FrameInput;

fn run(g: &mut VoxelGame, s: &mut Survival, input: FrameInput, seconds: f32) {
    let mut t = 0.0;
    while t < seconds {
        g.frame_with(&input, 0.05, s);
        t += 0.05;
    }
}

#[test]
fn low_bar_stops_regen_and_creative_never_hungers() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    g.restore_hunger("standard 17");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    g.apply_damage(DamageSource::Turret, 6);
    let hurt = g.vitals_view().health;
    run(&mut g, &mut s, FrameInput::default(), 20.0);
    assert_eq!(g.vitals_view().health, hurt, "饱腹低于 18 不回复");

    g.restore_hunger("standard 18");
    run(&mut g, &mut s, FrameInput::default(), 20.0);
    assert!(g.vitals_view().health > hurt, "饱腹 >= 18 时回复");

    s.mode = Mode::Creative;
    g.restore_hunger("standard 3");
    run(&mut g, &mut s, FrameInput::default(), 600.0);
    assert_eq!(g.hunger_view().bar, 20, "创造模式不消耗，条保持满");
}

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
