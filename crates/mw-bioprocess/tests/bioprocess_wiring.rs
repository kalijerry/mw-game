//! `mw-bioprocess` 跨模块接线与核心不变量集成测试。

use std::collections::BTreeSet;

use mw_bioprocess::{
    loops, route_profile, tally, BioRouteProfile, Pos, Tally, DATA_REACH, LOOPS_PER_SWITCH,
    LOOP_BONUS_SIZE, LOOP_BONUS_UNITS, SLOTS_PER_RACK, UNITS_PER_RACK,
};
use mw_coord::Coord;

const CONST_PROFILE: BioRouteProfile = route_profile();

fn set(points: &[Pos]) -> BTreeSet<Pos> {
    points.iter().copied().collect()
}

fn line_x(start: Coord, count: usize, y: Coord, z: Coord) -> Vec<Pos> {
    (0..count).map(|i| [start + i as Coord, y, z]).collect()
}

#[test]
fn route_profile_is_const_and_matches_exported_rules() {
    let profile = route_profile();
    assert_eq!(profile, CONST_PROFILE);
    assert_eq!(profile.base_units_per_rack, UNITS_PER_RACK);
    assert_eq!(
        profile.boosted_units_per_rack,
        UNITS_PER_RACK + LOOP_BONUS_UNITS
    );
    assert_eq!(profile.slots_per_rack, SLOTS_PER_RACK);
    assert_eq!(profile.loop_bonus_size, LOOP_BONUS_SIZE);
    assert_eq!(profile.data_reach, DATA_REACH);
    assert_eq!(profile.loops_per_switch, LOOPS_PER_SWITCH);
}

#[test]
fn empty_inputs_yield_empty_loops_and_zero_tally() {
    let empty: BTreeSet<Pos> = BTreeSet::new();
    let switches = set(&[[0, 0, 0]]);
    assert!(loops(&empty).is_empty());
    assert_eq!(tally(&empty, &empty, |_| true), Tally::default());
    assert_eq!(tally(&switches, &empty, |_| true), Tally::default());
    assert_eq!(tally(&switches, &empty, |_| false), Tally::default());
}

#[test]
fn loops_group_orthogonal_neighbors_and_split_diagonals_or_gaps() {
    // 一条跨 X/Y/Z 三轴的正交连通块，外加一个对角相邻点和一格空隙点。
    let racks = set(&[
        [2, 1, 0],
        [0, 0, 0],
        [1, 0, 0],
        [1, 1, 0],
        [1, 1, 1], // 与 [1,1,0] 沿 Z 轴紧邻，应归入同一回路。
        [2, 2, 1], // 与 [1,1,1] 对角相邻（距离 2），必须独立成环。
        [5, 0, 0], // 与主簇存在空隙，必须独立成环。
    ]);
    let groups = loops(&racks);
    assert_eq!(groups.len(), 3);
    assert_eq!(
        groups[0],
        vec![[0, 0, 0], [1, 0, 0], [1, 1, 0], [1, 1, 1], [2, 1, 0]]
    );
    assert_eq!(groups[1], vec![[2, 2, 1]]);
    assert_eq!(groups[2], vec![[5, 0, 0]]);

    // 守恒与不重复检查：所有回路并集与原集合完全一致。
    let mut flattened = BTreeSet::new();
    let mut count = 0usize;
    for group in &groups {
        assert!(!group.is_empty());
        assert!(group.windows(2).all(|w| w[0] < w[1]));
        count += group.len();
        flattened.extend(group.iter().copied());
    }
    assert_eq!(count, racks.len());
    assert_eq!(flattened, racks);
}

#[test]
fn loop_bonus_applies_at_exact_route_profile_threshold() {
    let profile = route_profile();
    let switches = set(&[[0, 0, 0]]);
    let n_below = profile.loop_bonus_size - 1;
    let n_exact = profile.loop_bonus_size;
    let n_above = profile.loop_bonus_size + 1;

    let below: BTreeSet<Pos> = line_x(0, n_below, 1, 0).into_iter().collect();
    let exact: BTreeSet<Pos> = line_x(0, n_exact, 1, 0).into_iter().collect();
    let above: BTreeSet<Pos> = line_x(0, n_above, 1, 0).into_iter().collect();

    let t_below = tally(&switches, &below, |_| true);
    assert_eq!(t_below.working, n_below as u32);
    assert_eq!(t_below.units, n_below as u32 * profile.base_units_per_rack);
    assert_eq!(t_below.slots, n_below as u32 * profile.slots_per_rack);

    let t_exact = tally(&switches, &exact, |_| true);
    assert_eq!(t_exact.working, n_exact as u32);
    assert_eq!(
        t_exact.units,
        n_exact as u32 * profile.boosted_units_per_rack
    );
    assert_eq!(t_exact.slots, n_exact as u32 * profile.slots_per_rack);

    let t_above = tally(&switches, &above, |_| true);
    assert_eq!(t_above.working, n_above as u32);
    assert_eq!(
        t_above.units,
        n_above as u32 * profile.boosted_units_per_rack
    );
    assert_eq!(t_above.slots, n_above as u32 * profile.slots_per_rack);
}

#[test]
fn halted_rack_stops_its_loop_without_breaking_data_relay_or_other_loops() {
    let profile = route_profile();
    let switches = set(&[[0, 0, 0]]);
    let loop_a = line_x(1, 2, 0, 0); // [1,0,0], [2,0,0]（直连交换机）
    let loop_b = line_x(5, 2, 0, 0); // [5,0,0], [6,0,0]（距 loop_a 末端 3 <= DATA_REACH）
    let far_unlinked = [[100, 0, 0]]; // 远端孤立回路，即使停机也应记为未连接而非停机

    let mut all = BTreeSet::new();
    all.extend(loop_a.iter().copied());
    all.extend(loop_b.iter().copied());
    all.extend(far_unlinked.iter().copied());

    // 停掉 loop_a 的一台与远端未连接的一台：loop_b 仍应经 loop_a 接力通电出算力。
    let t = tally(&switches, &all, |p| p != [1, 0, 0] && p != [100, 0, 0]);
    assert_eq!(t.racks, 5);
    assert_eq!(t.loops, 3);
    assert_eq!(t.halted, 1);
    assert_eq!(t.unlinked, 1);
    assert_eq!(t.working, 2);
    assert_eq!(t.units, 2 * profile.base_units_per_rack);
    assert_eq!(t.slots, 2 * profile.slots_per_rack);
}

#[test]
fn data_reach_uses_three_axis_manhattan_boundary_and_relays_in_chain() {
    let profile = route_profile();
    let reach = profile.data_reach as Coord;
    let switches = set(&[[0, 0, 0]]);

    // 恰好达到三轴曼哈顿距离上限（1 + 1 + 2 = 4）应接上。
    let at_boundary = set(&[[1, 1, reach - 2]]);
    let t_ok = tally(&switches, &at_boundary, |_| true);
    assert_eq!((t_ok.working, t_ok.unlinked), (1, 0));

    // 超出 1 格应无法接入。
    let beyond = set(&[[1, 1, reach - 1]]);
    let t_far = tally(&switches, &beyond, |_| true);
    assert_eq!((t_far.working, t_far.unlinked), (0, 1));

    // 三跳接力：每一跳恰好等于 DATA_REACH。
    let chain = set(&[[reach, 0, 0], [reach * 2, 0, 0], [reach * 3, 0, 0]]);
    let t_chain = tally(&switches, &chain, |_| true);
    assert_eq!(t_chain.loops, 3);
    assert_eq!(t_chain.working, 3);
    assert_eq!(t_chain.unlinked, 0);
}

#[test]
fn switch_ports_limit_linked_loops_and_scale_with_switch_count() {
    let profile = route_profile();
    let one_switch = set(&[[0, 0, 0]]);
    let two_switches = set(&[[0, 0, 0], [0, 0, 2]]);

    // 放置超过双倍端口上限的独立单格回路，且都在交换机数据线范围内。
    let total_loops = profile.loops_per_switch * 2 + 1;
    let racks: BTreeSet<Pos> = (0..total_loops).map(|i| [(i as Coord) * 2, 1, 0]).collect();

    let t_none = tally(&BTreeSet::new(), &racks, |_| true);
    assert_eq!(t_none.loops, total_loops as u32);
    assert_eq!(t_none.working, 0);
    assert_eq!(t_none.unlinked, total_loops as u32);

    let t_one = tally(&one_switch, &racks, |_| true);
    assert_eq!(t_one.loops, total_loops as u32);
    assert_eq!(t_one.working, profile.loops_per_switch as u32);
    assert_eq!(
        t_one.unlinked,
        (total_loops - profile.loops_per_switch) as u32
    );

    let t_two = tally(&two_switches, &racks, |_| true);
    assert_eq!(t_two.loops, total_loops as u32);
    assert_eq!(t_two.working, (profile.loops_per_switch * 2) as u32);
    assert_eq!(t_two.unlinked, 1);
}

#[test]
fn large_64bit_coords_keep_adjacency_and_saturate_extreme_distances() {
    let profile = route_profile();
    let reach = profile.data_reach as Coord;

    // 远超 32 位范围的坐标簇（靠近 Coord::MAX 与 Coord::MIN）。
    let hi: Coord = 1_000_000_000_000;
    let hi_switches = set(&[[hi, -hi, hi]]);
    let hi_racks = set(&[
        [hi + 1, -hi, hi],
        [hi + 2, -hi, hi],
        [hi + 2, -hi + 1, hi],
        [hi + 2, -hi + 1, hi + 1],
    ]);
    let t_hi = tally(&hi_switches, &hi_racks, |_| true);
    assert_eq!(t_hi.loops, 1);
    assert_eq!(t_hi.working, 4);
    assert_eq!(t_hi.units, 4 * profile.boosted_units_per_rack);
    assert_eq!(t_hi.slots, 4 * profile.slots_per_rack);

    // 极端上下界同时存在时，距离计算不得溢出或崩溃。
    let extreme_switches = set(&[[Coord::MIN, Coord::MIN, Coord::MIN]]);
    let extreme_racks = set(&[
        [Coord::MIN + 1, Coord::MIN, Coord::MIN],
        [Coord::MAX, Coord::MAX, Coord::MAX],
        [Coord::MAX - 1, Coord::MAX, Coord::MAX],
    ]);
    let t_ext = tally(&extreme_switches, &extreme_racks, |_| true);
    assert_eq!(t_ext.racks, 3);
    assert_eq!(t_ext.loops, 2);
    assert_eq!(t_ext.working, 1);
    assert_eq!(t_ext.unlinked, 1);

    // 跨原点负正坐标精确命中 DATA_REACH。
    let cross_sw = set(&[[-2, 0, 0]]);
    let cross_rack = set(&[[reach - 2, 0, 0]]);
    assert_eq!(tally(&cross_sw, &cross_rack, |_| true).working, 1);
    let cross_far = set(&[[reach - 1, 0, 0]]);
    assert_eq!(tally(&cross_sw, &cross_far, |_| true).unlinked, 1);
}

#[test]
fn tally_is_deterministic_across_repeated_calls_and_conserves_counts() {
    let profile = route_profile();
    let switches = set(&[[0, 0, 0]]);
    let racks = set(&[
        [0, 1, 0],
        [1, 1, 0],
        [2, 1, 0],
        [3, 1, 0],
        [0, 3, 0],
        [1, 3, 0],
        [100, 0, 0],
    ]);
    let running = |p: Pos| p[0] != 1 || p[1] != 3;
    let first = tally(&switches, &racks, running);
    let second = tally(&switches, &racks, running);
    assert_eq!(first, second);
    assert_eq!(first.racks, racks.len() as u32);
    assert_eq!(first.loops, 3);
    assert_eq!(first.working, 4);
    assert_eq!(first.halted, 1);
    assert_eq!(first.unlinked, 1);
    assert_eq!(first.units, 4 * profile.boosted_units_per_rack);
    assert_eq!(first.slots, first.working * profile.slots_per_rack);
}
