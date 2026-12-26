//! 展开实际绘制顺序，与逐条命令按距离段稳定排序的结果对照。
use super::near_first;
use crate::voxel::batch::{BatchPlan, DrawIndexedIndirectArgs, PageRun};
use std::cell::Cell;

fn page(plan: &mut BatchPlan, page: u32, slots: impl IntoIterator<Item = u32>) {
    for first_instance in slots {
        let cmd = DrawIndexedIndirectArgs {
            first_instance,
            first_index: plan.cmds.len() as u32 * 6,
            index_count: 6,
            instance_count: 1,
            base_vertex: 0,
        };
        plan.push(page, cmd);
    }
}

/// 命令在间接参数数组中的下标是唯一的，同一个槽位也可以拆出几条命令。
fn draws(plan: &BatchPlan) -> Vec<(u32, usize)> {
    let mut out = Vec::new();
    for &PageRun {
        page,
        first_cmd,
        cmd_count,
    } in &plan.runs
    {
        assert!(cmd_count > 0);
        let end = first_cmd.checked_add(cmd_count).unwrap() as usize;
        assert!(end <= plan.cmds.len());
        out.extend((first_cmd as usize..end).map(|i| (page, i)));
    }
    out
}

fn check(plan: &mut BatchPlan, distance_sq: impl Fn(u32) -> f32) -> usize {
    let original = plan.clone();
    let mut expected = draws(&original);
    expected.sort_by_key(|&(_, i)| {
        let d = distance_sq(original.cmds[i].first_instance);
        [2304., 12544., 57600.]
            .into_iter()
            .filter(|&cut| d >= cut)
            .count()
    });

    let calls = Cell::new(0);
    near_first(plan, |slot| {
        calls.set(calls.get() + 1);
        distance_sq(slot)
    });
    assert_eq!(plan.cmds, original.cmds, "间接参数必须完全不变");
    assert_eq!(draws(plan), expected, "逐条核对页号、命令下标和次序");
    assert!(plan
        .runs
        .windows(2)
        .all(|pair| pair[0].page != pair[1].page));
    assert!(plan.draw_calls(true) <= original.runs.len() * 4);
    assert_eq!(plan.draw_calls(false), original.cmds.len());
    calls.get()
}

#[test]
fn sparse_pages_keep_equal_distances_and_split_instances_in_order() {
    let mut plan = BatchPlan::default();
    // 每个边界的前一格、恰好相等与后一格，单位均为距离平方。
    let d = [
        0., 2303., 2304., 2305., 12543., 12544., 12545., 57599., 57600., 57601.,
    ];
    page(&mut plan, 1 << 31, [101, 102, 102, 104, 105, 107, 108]);
    page(&mut plan, 7, [200, 203, 206, 209]);
    page(&mut plan, u32::MAX, [300, 301, 304, 307, 309]);
    check(&mut plan, |slot| d[(slot % 10) as usize]);
    assert!(plan
        .runs
        .windows(2)
        .any(|pair| pair[0].first_cmd > pair[1].first_cmd));
}

#[test]
fn empty_single_and_too_many_pages_skip_distance_queries() {
    let mut plan = BatchPlan::default();
    for pages in [0, 1, 9, 32] {
        plan.clear();
        for p in 0..pages {
            page(&mut plan, p, [p * 2, p * 2 + 1]);
        }
        let original = plan.clone();
        near_first(&mut plan, |_| panic!("不分段时无需查询距离"));
        assert_eq!(plan, original);
    }
}

#[test]
fn empty_bands_and_adjacent_segments_cost_no_extra_draws() {
    let mut plan = BatchPlan::default();
    page(&mut plan, 0, [0, 1, 2, 3]);
    page(&mut plan, 1, [4]);
    let original = plan.clone();
    for distances in [[0.; 5], [90000.; 5], [1., 2500., 14400., 60000., 90000.]] {
        check(&mut plan, |slot| distances[slot as usize]);
        assert_eq!(plan, original);
    }
}

#[test]
fn eight_long_pages_use_at_most_three_binary_searches_each() {
    let mut plan = BatchPlan::default();
    for p in 0..8 {
        let start = p * 4096;
        page(&mut plan, p, start..start + 4096);
    }
    let calls = check(&mut plan, |slot| ((slot % 4096) as f32 / 8.).powi(2));
    assert_eq!(plan.draw_calls(true), 8 * 4);
    // 每页 2¹² 条命令，二分至多比较 13 次，最后一段直接取余下的范围。
    assert!(calls <= 8 * 3 * 13, "距离查询次数 {calls}");
}
