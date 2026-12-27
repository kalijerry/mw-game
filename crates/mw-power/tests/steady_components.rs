//! 多座工厂共用一次调度，只有一处负载在变。用同一场景对照完整求解。
#[allow(dead_code)]
mod common;
use common::forests::*;
use common::*;
use mw_power::*;
use std::time::{Duration, Instant};

/// 每个厂区的电池都在通过一条长主干充电。最后一个厂区有环路，负载逐拍改变。
fn factories(count: usize) -> Grid {
    const SPAN: usize = 128;
    let mut spec = GridSpec::default();
    for _ in 0..count {
        let start = spec.nodes;
        spec.nodes += SPAN;
        for n in start + 1..spec.nodes {
            spec.links.push(cable(n - 1, n, 0, 400));
        }
        for i in 0..16 {
            spec.sources.push(free(start, 0, 1, i, 0, 10));
            let mut battery = store(spec.nodes - 1, 0, 1, 200, 0, ChargeMode::Any);
            battery.port.seq = 100 + i;
            spec.stores.push(battery);
        }
    }
    spec.links
        .push(cable(spec.nodes - 2, spec.nodes - 1, 0, 40));
    let mut grid = Grid::new(spec);
    for id in 0..grid.spec().sources.len() {
        grid.set_free_output(id, 10);
    }
    grid
}

#[test]
fn changing_one_factory_preserves_other_charging_flows() {
    let grid = factories(50);
    let mut plan = SteadyFlow::default();
    let mut elapsed = Duration::ZERO;
    let mut reference = Duration::ZERO;
    for step in 0..13 {
        let loads = [load(0, grid.spec().nodes - 1, 0, 2, step + 1)];
        let start = Instant::now();
        let actual = plan.allocate(&grid, &FlowAllocator, &loads, &Serial);
        let scheduled = start.elapsed();
        let start = Instant::now();
        let expected = grid.dispatch(&loads);
        let solved = start.elapsed();
        assert_eq!(actual, expected);
        assert_eq!(actual.store_in.iter().sum::<Power>(), 8_000 - step - 1);
        if step > 0 {
            elapsed += scheduled;
            reference += solved;
        }
    }
    // 耗时只供对照，验收不依赖运行机速度。
    eprintln!("50 座工厂，预热后 12 次调度 {elapsed:?}，完整求解 {reference:?}");
}

fn check(plan: &mut SteadyFlow, grid: &Grid, loads: &[LoadReq]) -> Allocation {
    let got = plan.allocate(grid, &FlowAllocator, loads, &Serial);
    assert_eq!(got, grid.dispatch(loads));
    got
}

fn three_grids(battery: usize) -> Grid {
    let mut links = vec![cable(0, 1, 0, 3), cable(2, 3, 0, 10), cable(4, 5, 0, 10)];
    links[0].kind = LinkKind::Diode;
    let mut sources = vec![free(4, 0, 1, 0, 0, 10); 64];
    sources[0] = free(0, 0, 1, 0, 1, 10);
    let mut grid = Grid::new(GridSpec {
        nodes: 6,
        links,
        sources,
        stores: vec![store(battery, 0, 1, 1, 0, ChargeMode::Any)],
    });
    grid.set_stored(0, 1000);
    grid
}

#[test]
fn replay_exhausts_supplies_in_this_rounds_order_and_updates_waits() {
    let mut grid = three_grids(2);
    grid.set_free_output(0, 10);
    let mut plan = SteadyFlow::default();
    let a = load(1, 1, 0, 1, 4);
    let b = load(2, 3, 0, 1, 10);
    let c = load(3, 5, 0, 1, 10);
    // 电池排在发电机之后，尚有电时会盖过另一网的电缆瓶颈。
    for power in [0, 10, 0] {
        grid.set_free_output(1, power);
        assert_eq!(
            check(&mut plan, &grid, &[a, b, c]).loads[0].wait,
            Wait::NoPath
        );
        assert_eq!(
            check(&mut plan, &grid, &[b, a, c]).loads[1].wait,
            Wait::Link(0)
        );
    }
    // 用尽远端的电源后，另一个连通块欠电的原因也要变。
    grid.set_free_output(0, 3);
    let short = load(4, 0, 0, 1, 5);
    assert_eq!(
        check(&mut plan, &grid, &[short, b]).loads[0].wait,
        Wait::NoPath
    );
    assert_eq!(
        check(&mut plan, &grid, &[b, short]).loads[1].wait,
        Wait::SourceShort
    );
    grid.set_free_output(1, 10);
    assert_eq!(
        check(&mut plan, &grid, &[c, b, short]).loads[2].wait,
        Wait::SourceShort
    );
}

#[test]
fn shared_store_still_obeys_one_limit_across_two_grids() {
    let mut grid = three_grids(0);
    let extra = grid.add_store_port(0, port(2, 0, 1, 10));
    grid.set_free_output(1, 10);
    let mut plan = SteadyFlow::default();
    let a = load(1, 0, 0, 1, 8);
    let b = load(2, 3, 0, 1, 8);
    let c = load(3, 5, 0, 1, 5);
    assert_eq!(check(&mut plan, &grid, &[a, b, c]).store_out, [8, 0]);
    assert_eq!(check(&mut plan, &grid, &[b, c, a]).store_out, [0, 8]);
    grid.retire_store(extra);
    assert_eq!(check(&mut plan, &grid, &[b, c, a]).store_out, [8, 0]);
    let cable = grid.remove_cable(2).unwrap();
    assert_eq!(check(&mut plan, &grid, &[b, c, a]).loads[1].granted, 0);
    grid.insert_cable(2, cable).unwrap();
    assert_eq!(check(&mut plan, &grid, &[b, c, a]).loads[1].granted, 5);
}

/// 五个小网混合环、单向阀、远端连接与不同瓶颈。半数场景使用稀疏节点编号。
fn changing_grids(rng: &mut Rng, sparse: bool) -> Grid {
    let mut spec = GridSpec {
        nodes: if sparse { 300 } else { 30 },
        ..Default::default()
    };
    for start in (0..30).step_by(6) {
        for i in 0..6 {
            let mut link = cable(start + i, start + (i + 1) % 6, 0, rng.below(20));
            link.kind = match i {
                0 => LinkKind::Diode,
                1 => LinkKind::Remote,
                _ => link.kind,
            };
            spec.links.push(link);
        }
        for i in 0..14 {
            spec.sources
                .push(free(start + rng.pick(6), 0, 1, i, rng.below(4) as u8, 4));
        }
        spec.stores
            .push(store(start + 2, 0, 1, 1, 0, ChargeMode::FreeOnly));
    }
    let mut grid = Grid::new(spec);
    for id in 0..70 {
        grid.set_free_output(id, rng.below(5));
    }
    for id in 0..5 {
        grid.set_stored(id, rng.below(1000));
    }
    grid
}

#[test]
fn incremental_flow_matches_full_dispatch_through_edits_and_settlement() {
    for seed in 1..=24 {
        let mut rng = Rng(seed * 0x2545_f491);
        let mut grid = changing_grids(&mut rng, seed % 2 == 0);
        let mut plan = SteadyFlow::default();
        let mut loads: Vec<_> = (0..18)
            .map(|id| load(id, rng.pick(30), 0, 2, rng.below(21)))
            .collect();
        for step in 0..80 {
            let i = rng.pick(loads.len());
            match rng.pick(10) {
                0 => grid.set_free_output(rng.pick(70), rng.below(5)),
                1 => grid.set_stored(rng.pick(5), [0, 8, 500, 999, 1000][rng.pick(5)]),
                2 => loads[i].demand = rng.below(23),
                3 => loads[i].id = rng.pick(4),
                4 => loads[i].port = loads[rng.pick(loads.len())].port,
                5 => loads[i].port.width = 1 + rng.below(2) as u8,
                6 => {
                    loads[i].port.node = if rng.pick(5) == 0 {
                        usize::MAX
                    } else {
                        rng.pick(30)
                    }
                }
                7 => loads[i].min_tier ^= 1,
                8 => loads.rotate_left(i),
                _ => loads.swap(0, i),
            }
            if step == 30 {
                grid.insert_cable(0, cable(3, 7, 0, 10)).unwrap();
            } else if step == 55 {
                grid.remove_cable(0).unwrap();
            }
            let result = check(&mut plan, &grid, &loads);
            if step % 7 == 0 {
                grid.advance(&result, 1);
            }
        }
    }
}

/// 同一分配器可以实时切换优化。切换时连同整网答案一起丢掉旧的申请下标和分区记录。
#[test]
fn switching_component_reuse_discards_the_whole_snapshot_and_its_indices() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

    #[derive(Default)]
    struct Switch {
        enabled: AtomicBool,
        calls: AtomicUsize,
    }

    impl Allocator for Switch {
        fn supports_scheduled_flow(&self) -> bool {
            true
        }
        fn supports_ranked_trees(&self) -> bool {
            true
        }
        fn supports_component_windows(&self) -> bool {
            self.enabled.load(Relaxed)
        }
        fn allocate(&self, input: &AllocInput) -> Allocation {
            self.calls.fetch_add(1, Relaxed);
            FlowAllocator.allocate(input)
        }
    }

    let grid = factories(4);
    let req = [load(0, 1, 0, 1, 7)];
    for start in [true, false] {
        let allocator = Switch::default();
        let mut plan = SteadyFlow::default();
        let mut calls = 0;
        for (enabled, loads) in [
            (start, req.as_slice()),
            (!start, &[]),
            (start, &req),
            (!start, &req),
            (start, &[]),
        ] {
            allocator.enabled.store(enabled, Relaxed);
            let result = plan.allocate(&grid, &allocator, loads, &Serial);
            assert_eq!(result, grid.dispatch(loads));
            calls += usize::from(!enabled);
            assert_eq!(allocator.calls.load(Relaxed), calls);
        }
    }
}
