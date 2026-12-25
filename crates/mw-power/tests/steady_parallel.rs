//! 大型分叉树下 `SteadyFlow` 并行路径（折叠、前缀认领、汇总、流量求解）的确定性与重复端口边界核对。

#[allow(dead_code)]
mod common;

use common::forests::Serial;
use common::*;
use mw_power::*;

struct ScopedPool(usize);

impl PageExecutor for ScopedPool {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        if self.0 <= 1 || data.len() <= page_size {
            for (i, chunk) in data.chunks_mut(page_size).enumerate() {
                f(i * page_size, chunk);
            }
            return;
        }
        let chunk_count = data.len().div_ceil(page_size);
        let group = chunk_count.div_ceil(self.0).max(1) * page_size;
        std::thread::scope(|scope| {
            let mut base = 0;
            let mut rest = data;
            while !rest.is_empty() {
                let take = group.min(rest.len());
                let (part, tail) = rest.split_at_mut(take);
                let start = base;
                let f_ref = &f;
                scope.spawn(move || {
                    for (i, chunk) in part.chunks_mut(page_size).enumerate() {
                        f_ref(start + i * page_size, chunk);
                    }
                });
                base += take;
                rest = tail;
            }
        });
    }

    fn join<A: Send, B: Send>(
        &self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        if self.0 <= 1 {
            return (left(), right());
        }
        std::thread::scope(|scope| {
            let h = scope.spawn(right);
            let a = left();
            let b = h.join().expect("join thread panicked");
            (a, b)
        })
    }

    fn generate<T: Send, F: Fn(usize) -> T + Sync + Send>(
        &self,
        len: usize,
        page_size: usize,
        f: F,
    ) -> Vec<T> {
        if self.0 <= 1 || len <= page_size {
            return (0..len).map(f).collect();
        }
        let group = len.div_ceil(self.0).max(page_size);
        let parts: Vec<Vec<T>> = std::thread::scope(|scope| {
            let mut handles = Vec::new();
            let mut start = 0;
            while start < len {
                let end = (start + group).min(len);
                let f_ref = &f;
                handles.push(scope.spawn(move || (start..end).map(f_ref).collect::<Vec<T>>()));
                start = end;
            }
            handles
                .into_iter()
                .map(|h| h.join().expect("generate thread panicked"))
                .collect()
        });
        parts.into_iter().flatten().collect()
    }
}

struct ReversePool;

impl PageExecutor for ReversePool {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        page_size: usize,
        f: F,
    ) {
        for (i, chunk) in data.chunks_mut(page_size).enumerate().rev() {
            f(i * page_size, chunk);
        }
    }

    fn join<A: Send, B: Send>(
        &self,
        left: impl FnOnce() -> A + Send,
        right: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        let b = right();
        let a = left();
        (a, b)
    }
}

/// 构造一条主干挂 32 条支线的大型分叉树（>= 8,192 节点），同时覆盖电源、储能与紧缆段。
fn large_comb(rows: usize, per_row: usize, short_row: Option<usize>) -> Grid {
    let nodes = rows * per_row;
    let mut links = Vec::with_capacity(nodes - 1);
    let mut sources = Vec::with_capacity(rows * 3);
    let mut stores = Vec::new();
    for r in 0..rows {
        let head = r * per_row;
        if r > 0 {
            let cap = if short_row == Some(r) { 10 } else { 500_000 };
            links.push(cable((r - 1) * per_row, head, 0, cap));
        }
        for c in 1..per_row {
            let cap = if short_row == Some(r) && c == 1 {
                10
            } else {
                500_000
            };
            links.push(cable(head + c - 1, head + c, 0, cap));
        }
        for s in 0..3 {
            let node = head + 1 + s * 4;
            sources.push(free(node, 0, 4, (r * 3 + s) as u32, (s % 2) as u8, 25));
        }
        if r % 4 == 0 {
            stores.push(store(head + 2, 0, 4, 100, 0, ChargeMode::Any));
        }
    }
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    });
    for i in 0..grid.spec().sources.len() {
        let out = if short_row.is_some() && i % 5 == 0 {
            0
        } else {
            25
        };
        grid.set_free_output(i, out);
    }
    for i in 0..grid.spec().stores.len() {
        grid.set_stored(i, 50_000);
    }
    grid
}

fn build_loads(nodes: usize, per_row: usize) -> Vec<LoadReq> {
    let mut loads = Vec::new();
    for node in (0..nodes).step_by(2) {
        let mut req = load(loads.len(), node, 0, 1, 5);
        req.port.seq = 100 + node as u32;
        loads.push(req);
    }
    // 同节点重复 (node, seq) 且宽度不一：首笔因端口超限失败仍须锁定后续宽度上限。
    let dup_node = per_row + 3;
    loads.push(LoadReq {
        id: loads.len(),
        port: port(dup_node, 0, 1, 777),
        min_tier: 0,
        demand: 15,
    });
    loads.push(LoadReq {
        id: loads.len(),
        port: port(dup_node, 0, 2, 777),
        min_tier: 0,
        demand: 15,
    });
    // 零需求与跨 `sure` 边界重复端口。
    let cross_node = per_row * 5 + 1;
    loads.push(LoadReq {
        id: loads.len(),
        port: port(cross_node, 0, 1, 888),
        min_tier: 0,
        demand: 0,
    });
    loads.push(LoadReq {
        id: loads.len(),
        port: port(cross_node, 0, 1, 888),
        min_tier: 0,
        demand: 8,
    });
    loads.push(LoadReq {
        id: loads.len(),
        port: port(cross_node, 0, 1, 888),
        min_tier: 0,
        demand: 5,
    });
    // 不可用等级请求。
    loads.push(LoadReq {
        id: loads.len(),
        port: port(per_row * 2 + 5, 0, 1, 999),
        min_tier: 3,
        demand: 5,
    });
    loads
}

fn assert_alloc_eq(left: &Allocation, right: &Allocation, ctx: &str) {
    assert_eq!(left.loads.len(), right.loads.len(), "{ctx} loads len");
    for (i, (a, b)) in left.loads.iter().zip(&right.loads).enumerate() {
        assert_eq!(a, b, "{ctx} loads[{i}]");
    }
    assert_eq!(left.source_out, right.source_out, "{ctx} source_out");
    assert_eq!(left.store_out, right.store_out, "{ctx} store_out");
    assert_eq!(left.store_in, right.store_in, "{ctx} store_in");
    assert_eq!(left.link_used, right.link_used, "{ctx} link_used");
}

#[test]
fn large_forked_tree_matches_across_threads_and_duplicate_ports() {
    let (rows, per_row) = (32, 280);
    let mut grid = large_comb(rows, per_row, Some(18));
    let mut loads = build_loads(rows * per_row, per_row);
    let serial_ref = SteadyFlow::default().allocate(&grid, &FlowAllocator, &loads, &Serial);
    let rev_out = SteadyFlow::default().allocate(&grid, &FlowAllocator, &loads, &ReversePool);
    assert_alloc_eq(&rev_out, &serial_ref, "reverse");
    for th in [1, 2, 4, 8] {
        let mut kept = SteadyFlow::default();
        let pool = ScopedPool(th);
        let first = kept.allocate(&grid, &FlowAllocator, &loads, &pool);
        assert_alloc_eq(&first, &serial_ref, &format!("threads={th} first"));
        // 再次调用走 known=true 与 lost/sure 边界分支。
        loads.reverse();
        for (id, req) in loads.iter_mut().enumerate() {
            req.id = id;
        }
        let expected_rev = SteadyFlow::default().allocate(&grid, &FlowAllocator, &loads, &Serial);
        let second = kept.allocate(&grid, &FlowAllocator, &loads, &pool);
        assert_alloc_eq(&second, &expected_rev, &format!("threads={th} reversed"));
        // 恢复原序并微调供电触发 stale/served 重算。
        loads.reverse();
        for (id, req) in loads.iter_mut().enumerate() {
            req.id = id;
        }
        grid.set_free_output(0, 10);
        let expected_sup = SteadyFlow::default().allocate(&grid, &FlowAllocator, &loads, &Serial);
        let third = kept.allocate(&grid, &FlowAllocator, &loads, &pool);
        assert_alloc_eq(
            &third,
            &expected_sup,
            &format!("threads={th} supply change"),
        );
        grid.set_free_output(0, 0);
    }
    // 确认重复端口首笔失败仍压低了后续同 (node, seq) 请求的容量上限。
    let dup_idx = loads.iter().position(|r| r.port.seq == 777).unwrap();
    assert_eq!(serial_ref.loads[dup_idx].wait, Wait::PortLimit);
    assert_eq!(serial_ref.loads[dup_idx + 1].wait, Wait::PortLimit);
}
