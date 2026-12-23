//! 阶段 3 纯规则回归测试：工具/护甲运行期状态、共鸣特效、禁忌代价与临时方块还原。

use mw_enchant::*;

#[test]
fn area_work_sneak_downgrades_to_1x1_and_orients_by_face() {
    assert_eq!(area_work_offsets(0, 0, false), vec![[0, 0, 0]]);
    assert_eq!(area_work_offsets(1, 0, true), vec![[0, 0, 0]]);
    assert_eq!(area_work_offsets(2, 2, true), vec![[0, 0, 0]]);
    let l1_x = area_work_offsets(1, 0, false);
    assert_eq!(l1_x.len(), 3);
    assert!(l1_x.iter().all(|d| d[0] == 0 && d[2] == 0));
    let l2_y = area_work_offsets(2, 2, false);
    assert_eq!(l2_y.len(), 9);
    assert!(l2_y.iter().all(|d| d[1] == 0));
    let l2_z = area_work_offsets(2, 4, false);
    assert_eq!(l2_z.len(), 9);
    assert!(l2_z.iter().all(|d| d[2] == 0));
}

#[test]
fn vein_chain_bfs_is_deterministic_and_respects_global_cap_16() {
    let found = vein_chain_bfs([0, 0, 0], 100, |p| p[1] == 0 && p[2] == 0 && p[0] >= 0);
    assert_eq!(found.len(), usize::from(MAX_VEIN_CHAIN));
    assert_eq!(found[0], [0, 0, 0]);
    assert_eq!(found[1], [1, 0, 0]);
    assert_eq!(found[15], [15, 0, 0]);
    let again = vein_chain_bfs([0, 0, 0], 100, |p| p[1] == 0 && p[2] == 0 && p[0] >= 0);
    assert_eq!(found, again);
    assert!(vein_chain_bfs([0, 0, 0], 4, |_| false).is_empty());
}

#[test]
fn dig_mend_and_molten_magnet_intervals() {
    let mut rt = ToolRuntimeState::default();
    let mend_hits: Vec<usize> = (1..=8).filter(|_| rt.record_dig_mend(4)).collect();
    assert_eq!(mend_hits, vec![4, 8]);
    let free_hits: Vec<usize> = (1..=12).filter(|_| rt.molten_magnet_skips_wear()).collect();
    assert_eq!(free_hits, vec![6, 12]);
}

#[test]
fn curse_overheat_triggers_burns_and_cools_on_idle_or_water() {
    let mut rt = ToolRuntimeState::default();
    for i in 0..7u64 {
        assert_eq!(rt.record_overheat_mine(i * 1_000, false), (false, false));
        assert!(!rt.is_overheated(i * 1_000));
    }
    // 第 8 块（间隔 < 1500ms）触发 4000ms 过热
    assert_eq!(rt.record_overheat_mine(7_000, false), (true, false));
    assert!(rt.is_overheated(7_000));
    assert!(rt.is_overheated(10_999));
    // 过热期间继续挖掘受到 1 点可防烫伤
    assert_eq!(rt.record_overheat_mine(8_000, false), (false, true));
    // 自然到期恢复
    assert!(!rt.is_overheated(11_000));

    // 停手 >= 1500ms 清零计数
    for i in 0..5u64 {
        rt.record_overheat_mine(20_000 + i * 500, false);
    }
    assert_eq!(rt.overheat_streak, 5);
    rt.cool_overheat(20_000 + 2_000 + OVERHEAT_GAP_MS, false);
    assert_eq!(rt.overheat_streak, 0);

    // 浸水立即清除计数与过热状态
    for i in 0..8u64 {
        rt.record_overheat_mine(30_000 + i * 200, false);
    }
    assert!(rt.is_overheated(31_400));
    rt.cool_overheat(31_500, true);
    assert!(!rt.is_overheated(31_500));
    assert_eq!(rt.overheat_streak, 0);
}

#[test]
fn mine_speed_handles_overheat_and_aqua_breath_underwater() {
    assert_eq!(effective_mine_speed_permille(500, false, false, 0), 1_500);
    assert_eq!(effective_mine_speed_permille(500, true, false, 0), 500);
    assert_eq!(effective_mine_speed_permille(0, false, true, 0), 500);
    assert_eq!(effective_mine_speed_permille(0, false, true, 1), 750);
    assert_eq!(effective_mine_speed_permille(200, false, true, 2), 900);
}

#[test]
fn unstable_hysteresis_tool_and_armor_slots() {
    let mut tool = ToolRuntimeState::default();
    assert!(tool.update_unstable(200, true));
    assert!(!tool.update_unstable(199, true));
    assert!(!tool.update_unstable(499, true));
    assert!(tool.update_unstable(500, true));

    let mut armor = ArmorRuntimeState::default();
    assert!(armor.update_unstable_slot(1, 200, true));
    assert!(!armor.update_unstable_slot(1, 150, true));
    assert!(!armor.update_unstable_slot(1, 300, true));
    assert!(armor.update_unstable_slot(1, 500, true));
    // 其他槽位不受影响
    assert!(armor.update_unstable_slot(0, 100, false));
}

#[test]
fn temp_block_tracker_expires_and_never_overwrites_player_placement() {
    let mut tracker = TempBlockTracker::default();
    let (water, ice, player_stone) = (10u32, 20u32, 30u32);
    tracker.place([1, 63, 1], water, ice, 1_000, TEMP_BLOCK_TTL_MS);
    // 续期保留最初的 water，而非 ice
    tracker.place([1, 63, 1], ice, ice, 3_000, TEMP_BLOCK_TTL_MS);
    assert!(tracker.drain_expired(8_999).is_empty());
    let expired = tracker.drain_expired(9_000);
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].original, water);
    assert_eq!(expired[0].placed, ice);

    // 玩家把临时冰换成了石头：追踪器立刻忘掉该格，绝不还原覆写玩家方块
    tracker.place([2, 63, 2], water, ice, 1_000, TEMP_BLOCK_TTL_MS);
    tracker.on_block_changed([2, 63, 2], player_stone);
    assert!(tracker.is_empty());
    assert!(tracker.drain_expired(20_000).is_empty());
}

#[test]
fn feather_drop_magma_and_thorn_shock_math_and_cooldowns() {
    assert_eq!(apply_feather_drop_damage(10, 250, false, 10), 7);
    assert_eq!(apply_feather_drop_damage(10, 500, false, 10), 5);
    assert_eq!(apply_feather_drop_damage(10, 750, false, 10), 2);
    // WindGlide 额外 +3 格安全阈值（总计 6 格免伤）
    assert_eq!(apply_feather_drop_damage(3, 0, true, 6), 0);
    assert_eq!(apply_feather_drop_damage(4, 0, true, 7), 4);

    assert_eq!(apply_magma_damage(10, 300), 7);
    assert_eq!(apply_magma_damage(10, 600), 4);
    assert_eq!(apply_magma_damage(10, 1_000), 0);

    assert_eq!(thorn_shock_pulse_damage(0), 0);
    assert_eq!(thorn_shock_pulse_damage(2), 1);
    assert_eq!(thorn_shock_pulse_damage(10), 3);

    let mut armor = ArmorRuntimeState::default();
    assert!(armor.try_trigger_shock(1_000, 2_500));
    assert!(!armor.try_trigger_shock(3_499, 2_500));
    assert!(armor.try_trigger_shock(3_500, 2_500));
    assert!(armor.try_trigger_thorn(1_000));
    assert!(!armor.try_trigger_thorn(1_999));
    assert!(armor.try_trigger_thorn(2_000));
}

#[test]
fn stride_offsets_cover_expected_squares() {
    assert!(stride_offsets(0).is_empty());
    assert_eq!(stride_offsets(1).len(), 9);
    assert!(stride_offsets(1).iter().all(|d| d[1] == -1));
    assert_eq!(stride_offsets(2).len(), 25);
    assert!(stride_offsets(9).len() == 25);
}
