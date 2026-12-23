//! 电缆铺成片、到处是环：判不了名单的电网沿用整张求解的结果，每一步都须与重新求解逐项相同。
#[allow(dead_code)]
mod common;
use common::forests::*;
use common::*;
use mw_power::*;

/// 一片 `w`×`h` 的电缆，缺几段，也可能夹着单向阀；电源、电池随机放。
fn sheet(rng: &mut Rng, w: usize, h: usize) -> Grid {
    let nodes = w * h;
    let valves = rng.below(4) == 0;
    let mut links = Vec::new();
    for n in 0..nodes {
        for (inside, to) in [(n % w + 1 < w, n + 1), (n + w < nodes, n + w)] {
            if inside && rng.below(12) > 0 {
                let mut link = cable(n, to, 0, [6, 40, 400][rng.pick(3)]);
                if valves && rng.below(10) == 0 {
                    link.kind = LinkKind::Diode;
                }
                links.push(link);
            }
        }
    }
    let sources = (0..80)
        .map(|i| free(rng.pick(nodes), 0, 4, i, rng.below(3) as u8, 9))
        .collect();
    let stores = (0..6)
        .map(|i| {
            let any = [ChargeMode::Any, ChargeMode::FreeOnly][rng.pick(2)];
            let mut s = store(
                rng.pick(nodes),
                0,
                1 + rng.below(3) as u8,
                1,
                rng.below(3),
                any,
            );
            s.port.seq = 200 + i;
            s.capacity = 200 + rng.below(3_000);
            s
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    });
    if rng.below(3) == 0 {
        grid.add_store_port(rng.pick(6), port(rng.pick(nodes), 0, 2, 300));
    }
    for i in 0..80 {
        grid.set_free_output(i, rng.below(6));
    }
    grid
}

#[test]
fn a_reused_answer_is_the_one_a_full_solve_would_give() {
    let (mut moving, mut same) = (0, 0);
    for seed in 1..=120 {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed));
        let mut grid = sheet(&mut rng, 5, 6);
        let mut kept = SteadyFlow::default();
        let mut loads: Vec<_> = (0..rng.pick(12) + 1)
            .map(|i| load(i, rng.pick(30), 0, 4, 1 + rng.below(20)))
            .collect();
        let mut last = None;
        for step in 0..120 {
            match rng.below(40) {
                0 => grid.set_free_output(rng.pick(80), rng.below(9)),
                1 => loads[0].demand = 1 + rng.below(20),
                2 => grid.set_store_node(rng.pick(6), rng.pick(30)),
                3 => {
                    let held = rng.below(3_000);
                    grid.set_stored(rng.pick(6), held);
                }
                _ => {}
            }
            let held: Vec<_> = (0..6).map(|i| grid.stored(i)).collect();
            let full = FlowAllocator.allocate(&grid.allocation_input(&loads));
            let result = kept.allocate(&grid, &FlowAllocator, &loads, &Serial);
            assert_eq!(result, full, "{seed} {step}");
            let next = grid.next_event_ms(&full).unwrap_or(50);
            grid.advance(&full, next.min(1 + rng.below(40)));
            if let Some((before, answer)) = last.replace((held.clone(), full.clone())) {
                moving += usize::from(before != held);
                same += usize::from(before != held && answer == full);
            }
        }
    }
    // 存量一直在动而答案不变，正是沿用的场合；两种情况都要有足够多。
    assert!(same > 1_000 && moving - same > 500, "{moving} {same}");
}
