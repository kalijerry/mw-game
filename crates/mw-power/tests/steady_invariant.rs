//! 回归测试：`SteadyFlow::all_granted_invariant` 与供给变化后的缓冲复用一致性。

use mw_power::{
    Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, LoadReq, PageExecutor, Port, Source,
    SourceKind, SteadyFlow, TermStatus, Wait,
};

struct Serial;

impl PageExecutor for Serial {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        for (i, chunk) in data.chunks_mut(size).enumerate() {
            f(i * size, chunk);
        }
    }
}

fn port(node: usize, seq: u32, tier: u8, width: u8) -> Port {
    Port {
        node,
        tier,
        width,
        seq,
    }
}

fn forked_forest(nodes: usize) -> Grid {
    let mut links = Vec::with_capacity(nodes);
    for i in 1..nodes {
        links.push(Link {
            a: i - 1,
            b: i,
            capacity: 100_000,
            kind: LinkKind::Cable { rated_tier: 5 },
        });
    }
    // 增加分叉叶子，确保进入 `SteadyFlow::settle` 路径。
    links.push(Link {
        a: 1,
        b: nodes,
        capacity: 100_000,
        kind: LinkKind::Cable { rated_tier: 5 },
    });
    let sources: Vec<_> = (0..64)
        .map(|i| Source {
            port: port(i * 2, 0, 5, 100),
            priority: 0,
            max_output: 1_000,
            kind: SourceKind::Fuel,
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: nodes + 1,
        links,
        sources,
        stores: Vec::new(),
    });
    for i in 0..64 {
        grid.add_fuel(i, 10_000);
    }
    grid
}

#[test]
fn all_granted_invariant_holds_with_static_status_rejections() {
    let ov_node = 129usize;
    let grid = forked_forest(130);
    let mut loads: Vec<LoadReq> = (0..128)
        .map(|i| LoadReq {
            id: i,
            port: port(i, i as u32 + 1, 5, 1),
            min_tier: 0,
            demand: if i % 3 == 0 { 15 } else { 10 },
        })
        .collect();
    loads.push(LoadReq {
        id: loads.len(),
        port: port(ov_node, 900, 1, 1),
        min_tier: 0,
        demand: 20,
    });
    assert_eq!(
        grid.topology().load_status(&loads[128]),
        TermStatus::Overvoltage
    );

    let mut flow = SteadyFlow::default();
    let first = flow.allocate(&grid, &FlowAllocator, &loads, &Serial);
    assert!(flow.all_granted_invariant());
    assert_eq!(first.loads[128].wait, Wait::Status(TermStatus::Overvoltage));
    assert_eq!(first.loads[128].granted, 0);

    // 反转申请顺序：森林中全部有效申请均获批且无端口容量冲突，结果与流量应完全一致。
    let mut reordered: Vec<LoadReq> = loads
        .iter()
        .rev()
        .enumerate()
        .map(|(id, l)| LoadReq { id, ..*l })
        .collect();
    let second = flow.allocate(&grid, &FlowAllocator, &reordered, &Serial);
    assert!(flow.all_granted_invariant());
    assert_eq!(first.source_out, second.source_out);
    assert_eq!(first.store_out, second.store_out);
    assert_eq!(first.store_in, second.store_in);
    assert_eq!(first.link_used, second.link_used);
    assert_eq!(second.loads[0].wait, Wait::Status(TermStatus::Overvoltage));
    reordered.clear();
}

#[test]
fn all_granted_invariant_rejects_port_capacity_conflicts_and_shortages() {
    let grid = forked_forest(130);
    let mut flow = SteadyFlow::default();

    // 同 `(node, seq)` 宽端口先于窄端口，即使本轮全部获批也不能标记换序不变。
    let wide_cap = port(5, 77, 5, 10).capacity();
    let narrow_cap = port(5, 77, 5, 1).capacity();
    assert!(narrow_cap < wide_cap);
    let loads = vec![
        LoadReq {
            id: 0,
            port: port(5, 77, 5, 10),
            min_tier: 0,
            demand: narrow_cap,
        },
        LoadReq {
            id: 1,
            port: port(5, 77, 5, 1),
            min_tier: 0,
            demand: 1,
        },
    ];
    let got = flow.allocate(&grid, &FlowAllocator, &loads, &Serial);
    assert!(got.loads.iter().all(|r| r.wait == Wait::None));
    assert!(!flow.all_granted_invariant());

    // 换序后第二项会触发 `PortLimit`，证明上述保护确有必要。
    let flipped = vec![LoadReq { id: 0, ..loads[1] }, LoadReq { id: 1, ..loads[0] }];
    let flipped_got = flow.allocate(&grid, &FlowAllocator, &flipped, &Serial);
    assert_eq!(flipped_got.loads[1].wait, Wait::PortLimit);
    assert!(!flow.all_granted_invariant());

    // 存在 `SourceShort` 时也不得标记换序不变。
    let huge = vec![LoadReq {
        id: 0,
        port: port(10, 1, 5, 100),
        min_tier: 0,
        demand: 99_999,
    }];
    let short_got = flow.allocate(&grid, &FlowAllocator, &huge, &Serial);
    assert_eq!(short_got.loads[0].wait, Wait::SourceShort);
    assert!(!flow.all_granted_invariant());
}

#[test]
fn supply_changes_reuse_buffers_without_changing_results() {
    let mut grid = forked_forest(130);
    let loads: Vec<LoadReq> = (0..128)
        .map(|i| LoadReq {
            id: i,
            port: port(i, i as u32 + 1, 5, 2),
            min_tier: 0,
            demand: 25,
        })
        .collect();
    let mut reused = SteadyFlow::default();
    let _ = reused.allocate(&grid, &FlowAllocator, &loads, &Serial);

    // 逐轮改变可用电源数量，强制触发 `last_valid = false` 分支并复用底层缓冲。
    for step in 0..4usize {
        for s in (step * 16)..((step + 1) * 16) {
            grid.take_fuel(s);
        }
        let got = reused.allocate(&grid, &FlowAllocator, &loads, &Serial);
        let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
        assert_eq!(got.loads, expected.loads, "step={step}");
        assert_eq!(got.source_out, expected.source_out, "step={step}");
        assert_eq!(got.store_out, expected.store_out, "step={step}");
        assert_eq!(got.store_in, expected.store_in, "step={step}");
        assert_eq!(got.link_used, expected.link_used, "step={step}");
    }
}
