//! 从 `interaction` 拆出：`creative_break_is_instant_and_repeats_on_its_own_delay`、`survival_mining_still_takes_time_on_hard_blocks`、`holding_a_weapon_never_mines` 等。

use super::*;

#[test]
fn creative_break_is_instant_and_repeats_on_its_own_delay() {
    let (w, hit) = wall_hit();
    let cfg = PlayerConfig::default();
    let mut m = Mining::default();
    assert_eq!(
        m.update(&w, &cfg, Some(&hit), true, true, None, 0.016),
        MiningEvent::Break(hit.cell),
        "按下的第一帧就破，不管方块多硬"
    );
    let mut breaks = 0;
    let mut t = 0.0;
    while t < 1.0 {
        if let MiningEvent::Break(_) = m.update(&w, &cfg, Some(&hit), true, true, None, 0.016) {
            breaks += 1;
        }
        t += 0.016;
    }
    assert!(
        (5..=7).contains(&breaks),
        "按住 1 秒按 0.15 秒间隔该破 6 次左右，实际 {breaks}"
    );
    // 松开后再按，第一下立刻生效，不用等间隔。
    m.update(&w, &cfg, Some(&hit), false, true, None, 0.016);
    assert_eq!(
        m.update(&w, &cfg, Some(&hit), true, true, None, 0.016),
        MiningEvent::Break(hit.cell)
    );
}

#[test]
fn survival_mining_still_takes_time_on_hard_blocks() {
    let (w, hit) = wall_hit();
    let cfg = PlayerConfig::default();
    let mut m = Mining::default();
    for _ in 0..30 {
        let ev = m.update(&w, &cfg, Some(&hit), true, false, None, 0.016);
        assert!(!matches!(ev, MiningEvent::Break(_)), "硬方块不该半秒内挖开");
    }
}

#[test]
fn holding_a_weapon_never_mines() {
    let (w, _) = wall_hit();
    let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
    let attack = |weapon| FrameInput {
        attack_held: true,
        creative_break: true,
        holds_weapon: weapon,
        ..Default::default()
    };
    p.look.yaw = 0.0;
    p.look.pitch = 0.0;
    p.update(&w, &FrameInput::default(), 0.2);
    let swing = p.update(&w, &attack(true), 0.016);
    assert_eq!(swing.mining, MiningEvent::Idle);
    let dig = p.update(&w, &attack(false), 0.016);
    assert!(
        matches!(dig.mining, MiningEvent::Break(_)),
        "{:?}",
        dig.mining
    );
}

#[test]
fn flying_with_shift_held_still_uses_the_block_in_front() {
    let mut w = GridView::flat();
    w.block(0, 6, -3);
    w.usable.insert(CellVec::new(0, 6, -3));
    for (flying, sneak, expect_use) in [(true, true, true), (false, true, false)] {
        let mut p = Player::new(Vec3::new(0.5, 5.0, 0.5), PlayerConfig::default());
        p.look.pitch = 0.0;
        p.body.can_fly = true;
        p.body.flying = flying;
        let input = FrameInput {
            use_pressed: true,
            holds_block: true,
            movement: mw_player::MoveInput {
                sneak,
                ..Default::default()
            },
            ..Default::default()
        };
        let out = p.update(&w, &input, 1.0 / 60.0);
        let used = matches!(out.action, Some(UseAction::Use(_)));
        assert_eq!(
            used, expect_use,
            "flying={flying} sneak={sneak} {:?} {:?}",
            out.action, out.target
        );
    }
}
