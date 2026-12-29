//! `cinder_chase` 高差不可达筛选、改选目标与跳过冷却单元测试。

use super::bridge_progress::{horiz_dist_from_cell, BRIDGE_ARRIVE_HORIZ};
use super::cinder_chase::{
    select_sentinel, sentinel_unreachable_from_bridge, SentinelCand, SentinelSkipList, BRIDGE_Y,
    SENTINEL_ATTACK_RANGE,
};
use glam::DVec3;
use mw_world::BlockPos;

fn cand(id: u64, pos: DVec3, me: DVec3) -> SentinelCand {
    SentinelCand {
        id,
        pos,
        height: 2.0,
        dist: (pos - me).length() as f32,
    }
}

#[test]
fn skips_high_vertical_gap_scene_and_picks_reachable_target() {
    let me = DVec3::new(-20.391_314, 46.000_1, 30.229_833);
    let cell = BlockPos::new(-21, 46, 30);
    let low = DVec3::new(-22.154, 29.0, 31.098);
    let alt = DVec3::new(0.0, 45.0, 30.0);
    let low_cand = cand(1, low, me);
    assert!(low_cand.dist > 17.0);
    assert!(horiz_dist_from_cell(cell, low.as_vec3()) < BRIDGE_ARRIVE_HORIZ);
    assert!(sentinel_unreachable_from_bridge(
        cell,
        low,
        low_cand.dist,
        BRIDGE_Y
    ));

    let mut skip = SentinelSkipList::default();
    let chosen = select_sentinel(
        vec![low_cand, cand(2, alt, me)],
        me,
        cell,
        BRIDGE_Y,
        10.0,
        &mut skip,
    );
    assert_eq!(chosen.map(|c| c.id), Some(2));
    let summary = skip.summary(me.as_vec3());
    assert!(summary.contains("-22.154,29.000,31.098"), "{summary}");
    assert!(summary.contains("跳过不可达守卫 1 次"), "{summary}");
}

#[test]
fn skips_horiz_arrived_out_of_range_even_within_vertical_band() {
    let me = DVec3::new(-20.391_314, 46.000_1, 30.229_833);
    let cell = BlockPos::new(-21, 46, 30);
    let edge_low = DVec3::new(-22.154, 41.5, 31.098);
    let edge_cand = cand(3, edge_low, me);
    assert!((edge_low.y - BRIDGE_Y as f64).abs() <= f64::from(SENTINEL_ATTACK_RANGE));
    assert!(edge_cand.dist > SENTINEL_ATTACK_RANGE);
    assert!(horiz_dist_from_cell(cell, edge_low.as_vec3()) < BRIDGE_ARRIVE_HORIZ);
    assert!(sentinel_unreachable_from_bridge(
        cell,
        edge_low,
        edge_cand.dist,
        BRIDGE_Y
    ));

    let mut skip = SentinelSkipList::default();
    assert_eq!(
        select_sentinel(vec![edge_cand], me, cell, BRIDGE_Y, 20.0, &mut skip),
        None
    );
}

#[test]
fn melee_range_overrides_skip_and_climb_clears_skip() {
    let me = DVec3::new(-20.391_314, 46.000_1, 30.229_833);
    let cell = BlockPos::new(-21, 46, 30);
    let low = DVec3::new(-22.154, 29.0, 31.098);
    let mut skip = SentinelSkipList::default();
    skip.mark(7, low, me, 5.0);

    let near = cand(7, DVec3::new(-21.5, 45.0, 31.0), me);
    assert!(near.dist <= SENTINEL_ATTACK_RANGE);
    assert_eq!(
        select_sentinel(vec![near], me, cell, BRIDGE_Y, 6.0, &mut skip).map(|c| c.id),
        Some(7)
    );

    let climbed = cand(7, DVec3::new(-30.0, 45.0, 30.0), me);
    assert_eq!(
        select_sentinel(vec![climbed], me, cell, BRIDGE_Y, 7.0, &mut skip).map(|c| c.id),
        Some(7)
    );
}
