//! Compare every grant, wait reason, signed-flow magnitude and supply draw with
//! the original breadth-first search before advancing the grid one millisecond.

use super::common::*;
use mw_power::*;
mod compare_bfs_ops;

// The fixed traces below come from e6b6d36, before the routing optimization.
// Encode numeric fields explicitly so changes in debug formatting have no effect.
fn step(grid: &mut Grid, loads: &[LoadReq], trace: &mut u64) -> Allocation {
    let a = grid.dispatch(loads);
    let mut add = |value: u64| *trace = (*trace ^ value).wrapping_mul(0x0000_0100_0000_01b3);
    add(a.loads.len() as u64);
    for result in &a.loads {
        add(result.id as u64);
        add(result.granted);
        add(match result.wait {
            Wait::None => 0,
            Wait::PortLimit => 1,
            Wait::SourceShort => 2,
            Wait::NoPath => 3,
            Wait::Status(TermStatus::Ok) => 4,
            Wait::Status(TermStatus::NoSupply) => 5,
            Wait::Status(TermStatus::Overvoltage) => 6,
            Wait::Status(TermStatus::TierTooLow) => 7,
            Wait::Status(TermStatus::TierConflict) => 8,
            Wait::Link(i) => 9 + i as u64,
        });
    }
    for values in [&a.source_out, &a.store_out, &a.store_in, &a.link_used] {
        add(values.len() as u64);
        for &value in values {
            add(value);
        }
    }
    add(grid.next_event_ms(&a).unwrap_or(0));
    grid.advance(&a, 1);
    for i in 0..grid.spec().sources.len() {
        add(grid.fuel(i));
    }
    for i in 0..grid.spec().stores.len() {
        add(grid.stored(i));
    }
    a
}

#[test]
fn long_trunk_fuel_and_load_changes_rewiring_and_islands() {
    let mut trace = 0;
    const N: usize = 128;
    let links: Vec<_> = (1..N)
        .rev()
        .map(|i| {
            let (a, b) = if i % 2 == 0 { (i - 1, i) } else { (i, i - 1) };
            cable(a, b, 1, if i % 5 == 0 { 40 } else { Power::MAX })
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: N,
        links: links.clone(),
        sources: (0..N)
            .step_by(8)
            .map(|i| Source {
                kind: SourceKind::Fuel,
                ..free(i, 1, 6, i as u32, (i % 3) as u8, 160)
            })
            .collect(),
        stores: vec![],
    });
    for i in 0..grid.spec().sources.len() {
        grid.add_fuel(i, if i == 0 { 327 } else { 10_000 });
    }
    let mut loads: Vec<_> = (0..N).map(|i| load(i, i, 1, 1, 20)).collect();
    for now in 0..18 {
        match now {
            4 => grid.add_fuel(0, 1000),
            5 => loads[63].demand = 0,
            6 => loads[63].demand = 20,
            7 => loads.reverse(),
            8 => {
                let mut split = links.clone();
                split.remove(N / 2 - 1);
                grid.set_network(N, split);
            }
            10 => grid.set_network(N, links.clone()),
            11 => grid.set_source_node(0, N - 1),
            12 => grid.set_source_node(0, 0),
            13 => {
                let mut fork = links.clone();
                fork[0] = cable(1, N - 1, 1, 0);
                grid.set_network(N, fork);
            }
            14 => grid.set_network(N, links.clone()),
            15 => {
                grid.retire_source(1);
            }
            16 => {
                let i = grid.add_source(free(8, 1, 6, 8, 2, 160));
                grid.set_free_output(i, 160);
            }
            _ => {}
        }
        step(&mut grid, &loads, &mut trace);
    }
    assert_eq!(trace, 0xb5a2_3ecb_6d50_b447);
}

#[test]
fn remote_supply_can_override_the_nearest_bottleneck_on_failure() {
    let mut grid = Grid::new(GridSpec {
        nodes: 4,
        links: vec![cable(0, 1, 1, 3), cable(2, 1, 1, 3)],
        sources: vec![
            free(0, 1, 1, 0, 0, 9),
            free(3, 1, 1, 1, 1, 9),
            free(2, 1, 1, 2, 1, 2),
        ],
        stores: vec![],
    });
    grid.set_free_output(0, 9);
    grid.set_free_output(2, 2);
    let loads = [load(0, 2, 1, 1, 6), load(1, 2, 1, 1, 4)];
    for (remote, wait) in [(0, Wait::Link(1)), (9, Wait::NoPath), (0, Wait::Link(1))] {
        grid.set_free_output(1, remote);
        let a = grid.dispatch(&loads);
        assert_eq!(a.loads[0].wait, wait);
        // Rolling back the failed batch leaves all five local units available.
        assert_eq!(granted(&a), [0, 4]);
        assert_eq!(a.source_out, [3, 0, 1]);
        assert_eq!(a.link_used, [3, 3]);
    }
}

#[test]
fn transformer_storage_loss_and_cycles_during_charge_and_discharge() {
    let mut trace = 0;
    let mut links = vec![
        cable(1, 0, 2, 12),
        Link {
            a: 1,
            b: 2,
            kind: LinkKind::Transformer { high_tier: 2 },
            capacity: 9,
        },
        cable(3, 2, 1, 7),
        cable(2, 4, 1, 8),
    ];
    let mut grid = Grid::new(GridSpec {
        nodes: 5,
        links: links.clone(),
        sources: vec![
            Source {
                kind: SourceKind::Fuel,
                ..free(0, 2, 1, 0, 2, 12)
            },
            free(3, 1, 1, 1, 0, 30),
            free(4, 2, 1, 2, 0, 90),
        ],
        stores: vec![
            store(1, 2, 1, 1, 1, ChargeMode::FreeOnly),
            store(4, 1, 1, 1, 3, ChargeMode::Any),
        ],
    });
    grid.add_fuel(0, 37);
    grid.set_free_output(2, 90); // Conflicting tier.
    grid.set_stored(0, 5);
    grid.set_stored(1, 18);
    let mut loads = [
        load(0, 0, 1, 1, 1), // Overvoltage.
        load(1, 4, 2, 1, 1), // Tier too low.
        load(2, 3, 1, 1, 11),
        load(3, 4, 1, 1, 7),
    ];
    for now in 0..20 {
        match now {
            2 => grid.set_free_output(1, 30),
            4 => loads[2].demand = 0,
            5 => links.push(cable(3, 4, 1, 2)), // Cycle.
            7 => links.push(cable(4, 2, 1, 3)), // Parallel cables.
            9 => grid.set_free_output(1, 0),
            10 => links.truncate(4),
            12 => links[2] = cable(3, 2, 0, 7), // Below segment tier.
            13 => grid.set_free_output(1, 30),
            15 => links[2] = cable(3, 2, 1, 7),
            16 => grid.set_store_node(1, 2),
            _ => {}
        }
        if matches!(now, 5 | 7 | 10 | 12 | 15) {
            grid.set_network(5, links.clone());
        }
        let a = step(&mut grid, &loads, &mut trace);
        assert_eq!(a.loads[0].wait, Wait::Status(TermStatus::Overvoltage));
        assert_eq!(a.loads[1].wait, Wait::Status(TermStatus::TierTooLow));
        assert_eq!(a.source_out[2], 0);
    }
    assert_eq!(trace, 0x2d56_4765_658c_db3d);
}
