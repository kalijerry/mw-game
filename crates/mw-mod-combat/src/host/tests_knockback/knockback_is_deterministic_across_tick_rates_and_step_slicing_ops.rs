//! 从 `tests_knockback` 拆出：`knockback_is_deterministic_across_tick_rates_and_step_slicing`、`invuln_window_stun_pause_and_player_cooldown`、`blast_impulse_reuses_hit_push_and_moves_mob`。

use super::*;

#[test]
fn knockback_is_deterministic_across_tick_rates_and_step_slicing() {
    let hz_20 = run_knockback_schedule(&[50; 20]);
    let mut sixty = Vec::with_capacity(60);
    for i in 0..60 {
        sixty.push(if i % 3 == 0 { 16 } else { 17 });
    }
    assert_eq!(sixty.iter().sum::<u64>(), 1_000);
    let hz_60 = run_knockback_schedule(&sixty);
    let one_shot = run_knockback_schedule(&[1_000]);
    let fifty_steps = run_knockback_schedule(&[20; 50]);
    assert_eq!(hz_20, hz_60);
    assert_eq!(hz_20, one_shot);
    assert_eq!(hz_20, fifty_steps);
    // 水平约 2–3 格（默认木剑推力 6 m/s、上抛 3.5 m/s）。
    let moved = hz_20.pos_mm[0] - 5_000;
    assert!((2_000..=3_000).contains(&moved), "位移 {moved} mm");
    assert_eq!(hz_20.pos_mm[1], 5_000);
    assert_eq!(hz_20.vel_mm_s, [0, 0, 0]);
}

#[test]
fn invuln_window_stun_pause_and_player_cooldown() {
    let flat = Flat { light: 0 };
    let mut host = open_empty(1);
    let start = at(5_000, 0);
    let (s1, p1) = host.melee_strike(
        1_000,
        1,
        &start,
        Some(WOODEN_SWORD),
        [3_000, 5_000, 0],
        false,
    );
    assert_eq!(s1, Strike::Hit);
    let pose = p1.unwrap();
    let hp_after_first = host.view().enemies[&1].fighter.hp;
    assert_eq!(hp_after_first, BASE_MOB_HP - WOODEN_SWORD_DAMAGE);
    // 400 ms 无敌窗口内不再受近战伤害、也不再被击退。
    let (s2, p2) = host.melee_strike(
        1_000 + MELEE_INVULN_MS - 1,
        1,
        &pose,
        Some(IRON_SWORD),
        [3_000, 5_000, 0],
        true,
    );
    assert_eq!((s2, p2), (Strike::Immune, None));
    assert_eq!(host.view().enemies[&1].fighter.hp, hp_after_first);
    // 硬直窗口（300 ms）内 AI 暂停主动移动，只执行击退。
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    assert!(host.is_knocked_back(1_000 + KNOCKBACK_STUN_MS - 1, 1));
    let out = host.step_ai(1_050, 50, &[(1, pose)], &me, &flat);
    assert_eq!(out.frozen, vec![1]);
    assert!(out.poses[0].1.pos_mm[0] > pose.pos_mm[0], "仍按击退方向飞");
    // 满 400 ms 后可以再次命中。
    let (s3, _) = host.melee_strike(
        1_000 + MELEE_INVULN_MS,
        1,
        &out.poses[0].1,
        Some(WOODEN_SWORD),
        [3_000, 5_000, 0],
        false,
    );
    assert_eq!(s3, Strike::Hit);
    // 玩家攻速冷却 400 ms。
    host.note_player_attack(2_000, 7);
    assert!(!host.player_can_attack(2_000 + PLAYER_ATTACK_COOLDOWN_MS - 1, 7));
    assert!(host.player_can_attack(2_000 + PLAYER_ATTACK_COOLDOWN_MS, 7));
    assert!(host.player_can_attack(2_000, 8), "其他玩家不受影响");
}

#[test]
fn blast_impulse_reuses_hit_push_and_moves_mob() {
    let flat = Flat { light: 0 };
    let mut host = open_empty(1);
    let start = at(5_000, 5_000);
    let pushed = host
        .apply_blast_impulse(100, 1, &start, [12, 0, 0], 48)
        .expect("爆炸应产生推力");
    assert!(pushed.vel_mm_s[0] > 0 && pushed.vel_mm_s[1] > 0);
    let mut pose = pushed;
    for step in 1..=30 {
        let out = host.step_knockback(100 + step * 50, &[(1, pose)], &flat);
        if let Some((_, next)) = out.into_iter().next() {
            pose = next;
        }
    }
    assert!(pose.pos_mm[0] > start.pos_mm[0] + 1_500);
    assert_eq!(pose.pos_mm[1], 5_000);
    assert_eq!(pose.vel_mm_s, [0, 0, 0]);
}
