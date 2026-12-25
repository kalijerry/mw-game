//! 验证多连通分量并行瓶颈查找与深树延迟切换 `Headroom` 的结果与串行完全一致。

use mw_power::{
    Allocator, FlowAllocator, Grid, GridSpec, Link, LinkKind, LoadReq, PageExecutor, Port, Source,
    SourceKind, SteadyFlow,
};
use std::sync::atomic::{AtomicUsize, Ordering};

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

struct Reverse {
    chunks: AtomicUsize,
}

impl PageExecutor for Reverse {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        let count = data.len().div_ceil(size);
        let mut ranges: Vec<_> = (0..count).collect();
        ranges.reverse();
        for _ in ranges {
            self.chunks.fetch_add(1, Ordering::Relaxed);
        }
        // 以逆序访问各分片，确保合并逻辑不依赖完成先后。
        let mut slices: Vec<(usize, &mut [T])> = data
            .chunks_mut(size)
            .enumerate()
            .map(|(i, c)| (i * size, c))
            .collect();
        slices.reverse();
        for (base, chunk) in slices {
            f(base, chunk);
        }
    }
}

fn port(node: usize, seq: u32, width: u8) -> Port {
    Port {
        node,
        tier: 5,
        width,
        seq,
    }
}

fn two_component_forest() -> (Grid, Vec<LoadReq>) {
    // 两个独立连通分量（各带分叉以满足 `Tree::forks()`），合计超过 4096 个节点与 64 个电源，
    // 确保触发多分量并行 `causes`。
    let per_comp = 2400usize;
    let total = per_comp * 2 + 2;
    let mut links = Vec::new();
    let mut sources = Vec::new();
    let mut loads = Vec::new();
    for c in 0..2 {
        let base = c * per_comp;
        for i in 1..per_comp {
            let cap = if i % 40 == 0 { 10 } else { 100_000 };
            links.push(Link {
                a: base + i - 1,
                b: base + i,
                capacity: cap,
                kind: LinkKind::Cable { rated_tier: 5 },
            });
        }
        // 增加分叉叶子，确保进入 `SteadyFlow::settle` 路径。
        links.push(Link {
            a: base + 1,
            b: per_comp * 2 + c,
            capacity: 100_000,
            kind: LinkKind::Cable { rated_tier: 5 },
        });
        // 每个分量放入 40 台电源，前 36 台供给充足，尾段因容量受限而缺电。
        for k in 0..40 {
            let node = base + k * 60;
            sources.push(Source {
                port: port(node, 0, 100),
                priority: (k % 4) as u8,
                max_output: 1000,
                kind: SourceKind::Fuel,
            });
        }
        for i in 0..per_comp {
            let demand = if i % 60 == 39 { 20 } else { 5 };
            loads.push(LoadReq {
                id: loads.len(),
                port: port(base + i, (i + 1) as u32, 10),
                min_tier: 0,
                demand,
            });
        }
    }
    let mut grid = Grid::new(GridSpec {
        nodes: total,
        links,
        sources,
        stores: Vec::new(),
    });
    for i in 0..80 {
        grid.add_fuel(i, if i % 10 == 9 { 0 } else { 500 });
    }
    (grid, loads)
}

#[test]
fn multi_component_causes_match_serial_under_reverse_order() {
    let (grid, loads) = two_component_forest();
    let mut serial = SteadyFlow::default();
    let mut reverse = SteadyFlow::default();
    let exec = Reverse {
        chunks: AtomicUsize::new(0),
    };
    let expected = serial.allocate(&grid, &FlowAllocator, &loads, &Serial);
    let actual = reverse.allocate(&grid, &FlowAllocator, &loads, &exec);
    assert_eq!(expected, actual);
    assert!(exec.chunks.load(Ordering::Relaxed) >= 2);
}

#[test]
fn parallel_grants_preserve_first_seen_port_budget_on_large_batches() {
    let nodes = 4_096usize;
    let mut links = Vec::with_capacity(nodes);
    for i in 1..nodes {
        links.push(Link {
            a: i - 1,
            b: i,
            capacity: 1_000_000,
            kind: LinkKind::Cable { rated_tier: 5 },
        });
    }
    // 增加分叉叶子，确保进入 `SteadyFlow::settle` 并行预检路径。
    links.push(Link {
        a: 1,
        b: nodes,
        capacity: 1_000_000,
        kind: LinkKind::Cable { rated_tier: 5 },
    });
    let sources: Vec<_> = (0..64)
        .map(|i| Source {
            port: port(i * 60, 0, 100),
            priority: 0,
            max_output: 100_000,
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
        grid.add_fuel(i, 100_000);
    }
    let mut loads = Vec::with_capacity(nodes);
    for i in 0..nodes {
        // 复用同一端口并交替传入不同宽度，验证并行预检不跳过首次容量登记。
        let (seq, width, demand) = if i % 50 == 0 {
            (7, 1, 20)
        } else if i % 50 == 1 {
            (7, 10, 5)
        } else {
            (i as u32 + 100, 1, 2)
        };
        let node = if i % 50 == 1 { i - 1 } else { i };
        loads.push(LoadReq {
            id: i,
            port: port(node, seq, width),
            min_tier: 0,
            demand,
        });
    }
    let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
    let mut flow = SteadyFlow::default();
    let exec = Reverse {
        chunks: AtomicUsize::new(0),
    };
    let actual = flow.allocate(&grid, &FlowAllocator, &loads, &exec);
    assert!(exec.chunks.load(Ordering::Relaxed) >= 2);
    assert_eq!(expected.loads, actual.loads);
    assert_eq!(expected.source_out, actual.source_out);
    assert_eq!(expected.link_used, actual.link_used);
}

#[test]
fn zero_demand_registers_first_seen_port_budget_in_parallel_prep() {
    let nodes = 4_096usize;
    let cap1 = port(10, 99, 1).capacity();
    let wire_cap = cap1.saturating_mul(200);
    let mut links = Vec::with_capacity(nodes);
    for i in 1..nodes {
        links.push(Link {
            a: i - 1,
            b: i,
            capacity: wire_cap,
            kind: LinkKind::Cable { rated_tier: 5 },
        });
    }
    links.push(Link {
        a: 1,
        b: nodes,
        capacity: wire_cap,
        kind: LinkKind::Cable { rated_tier: 5 },
    });
    let sources: Vec<_> = (0..64)
        .map(|i| Source {
            port: port(i * 60, 0, 100),
            priority: 0,
            max_output: wire_cap,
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
        grid.add_fuel(i, wire_cap);
    }
    let demand_over_narrow = cap1 + 1;
    let mut loads = Vec::with_capacity(nodes);
    for i in 0..nodes {
        // 窄端口零需求请求先于同端口宽端口正需求请求，并行预检仍须登记首次端口容量。
        let (node, seq, width, demand) = if i == 10 {
            (10, 99, 1, 0)
        } else if i == 11 {
            (10, 99, 10, demand_over_narrow)
        } else {
            (i, i as u32 + 1000, 1, 2)
        };
        loads.push(LoadReq {
            id: i,
            port: port(node, seq, width),
            min_tier: 0,
            demand,
        });
    }
    let expected = FlowAllocator.allocate(&grid.allocation_input(&loads));
    let mut flow = SteadyFlow::default();
    let exec = Reverse {
        chunks: AtomicUsize::new(0),
    };
    let actual = flow.allocate(&grid, &FlowAllocator, &loads, &exec);
    assert!(exec.chunks.load(Ordering::Relaxed) >= 2);
    assert_eq!(expected.loads, actual.loads);
    assert_eq!(expected.source_out, actual.source_out);
    assert_eq!(expected.link_used, actual.link_used);
    assert_eq!(actual.loads[11].wait, mw_power::Wait::PortLimit);
    assert_eq!(actual.loads[11].granted, 0);
}
