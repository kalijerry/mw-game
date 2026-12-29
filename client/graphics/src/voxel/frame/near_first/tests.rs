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

#[test]
fn monotonic_and_already_banded_plans_keep_runs_allocation_intact() {
    let mut plan = BatchPlan::default();
    page(&mut plan, 0, [0, 1]);
    page(&mut plan, 1, [2, 3]);
    page(&mut plan, 2, [4, 5]);
    page(&mut plan, 3, [6, 7]);
    let d = [100., 500., 3000., 4000., 20000., 30000., 60000., 70000.];
    let ptr = plan.runs.as_ptr();
    let cap = plan.runs.capacity();
    check(&mut plan, |slot| d[slot as usize]);
    assert_eq!(plan.runs.as_ptr(), ptr);
    assert_eq!(plan.runs.capacity(), cap);

    // 所有命令落在同一远段时同样无需改写 runs。
    let all_far = [60000.; 8];
    check(&mut plan, |slot| all_far[slot as usize]);
    assert_eq!(plan.runs.as_ptr(), ptr);
    assert_eq!(plan.runs.capacity(), cap);

    // 已经按段重排的 2 页 2 段计划再次调用时不改写 runs。
    plan.clear();
    page(&mut plan, 0, [0, 2]);
    page(&mut plan, 1, [1, 3]);
    let d2 = [100., 200., 5000., 6000.];
    check(&mut plan, |slot| d2[slot as usize]);
    assert_eq!(plan.runs.len(), 4);
    let banded_ptr = plan.runs.as_ptr();
    let banded_cap = plan.runs.capacity();
    check(&mut plan, |slot| d2[slot as usize]);
    assert_eq!(plan.runs.as_ptr(), banded_ptr);
    assert_eq!(plan.runs.capacity(), banded_cap);
}

#[test]
fn duplicate_slots_and_two_command_pages_skip_redundant_queries() {
    let mut plan = BatchPlan::default();
    page(&mut plan, 0, std::iter::repeat_n(10, 64));
    page(&mut plan, 1, [20, 21]);
    let calls = check(&mut plan, |slot| match slot {
        10 => 60000.,
        20 => 100.,
        _ => 70000.,
    });
    // 页 0 同槽位只查 1 次；页 1 两命令跨三段只查首尾 2 次。
    assert_eq!(calls, 3);

    // 单界限与多界限的奇数长度页不重查首尾与中点。
    plan.clear();
    page(&mut plan, 0, [0, 1, 2, 3, 4]);
    page(&mut plan, 1, [0, 1, 2]);
    let d = [0., 100., 2304., 12544., 57600.];
    let calls = check(&mut plan, |slot| d[slot as usize]);
    assert!(calls <= 5 + 3, "跨界限小页不应重复查询，实际 {calls}");
}

#[test]
fn clustered_cuts_and_long_face_runs_save_distance_queries() {
    let mut plan = BatchPlan::default();
    // 只有最末条落在远段，旧交错二分每轮会重复查同一探测点 3 次。
    for p in 0..2 {
        let base = p * 4096;
        page(&mut plan, p, base..base + 4096);
    }
    let calls = check(
        &mut plan,
        |slot| {
            if slot % 4096 == 4095 {
                90000.
            } else {
                100.
            }
        },
    );
    assert!(calls <= 2 * 16, "聚集区间应单路收窄，实际 {calls}");

    // 悬崖落在页内前段或中段时，narrow 返回的切点必须精确指向 hi。
    plan.clear();
    page(&mut plan, 0, [0, 1, 2, 3]);
    page(&mut plan, 1, [0, 1, 2, 3]);
    check(&mut plan, |slot| if slot == 0 { 10. } else { 90000. });

    // 长面/朝向拆分导致多命令共享槽位时，保留并发访存并仍低于旧上界。
    plan.clear();
    for p in 0..2 {
        let slots = (0..256).flat_map(|c| std::iter::repeat_n(p * 256 + c, 16));
        page(&mut plan, p, slots);
    }
    let calls = check(&mut plan, |slot| ((slot % 256) as f32 * 2.).powi(2));
    assert!(calls <= 2 * 36, "多命令页不应超过旧查询次数，实际 {calls}");
}

#[test]
fn empty_and_adjacent_same_page_runs_still_merge_cleanly() {
    let mut plan = BatchPlan::default();
    page(&mut plan, 0, [0, 1]);
    plan.runs.push(PageRun {
        page: 5,
        first_cmd: 2,
        cmd_count: 0,
    });
    plan.cmds.push(DrawIndexedIndirectArgs {
        first_instance: 2,
        first_index: 12,
        index_count: 6,
        instance_count: 1,
        base_vertex: 0,
    });
    plan.runs.push(PageRun {
        page: 0,
        first_cmd: 2,
        cmd_count: 1,
    });
    let d = [100., 3000., 60000.];
    let want_cmds = plan.cmds.clone();
    near_first(&mut plan, |slot| d[slot as usize]);
    assert_eq!(plan.cmds, want_cmds);
    assert_eq!(
        plan.runs,
        vec![PageRun {
            page: 0,
            first_cmd: 0,
            cmd_count: 3,
        }]
    );
}
