//! `choices` 的测试。

use super::*;
use mw_machine::{Inventory, Mode};
use mw_power::Port;

#[test]
fn sparse_selection_matches_table_order_for_all_subsets() {
    let mut s = Station::default();
    for (id, inputs) in [
        vec![(8, 2), (5, 1)],
        vec![(3, 2)],
        vec![(8, 1)],
        vec![],
        vec![(5, 1)],
    ]
    .into_iter()
    .enumerate()
    {
        s.push(Recipe {
            id: id as u32,
            min_tier: 0,
            inputs,
            outputs: vec![],
            modes: vec![Mode {
                duration_ms: 1,
                power: 0,
            }],
            fluids: Default::default(),
        });
    }
    for mut stock in 0..64 {
        let mut m = Machine::new(
            0,
            1,
            Port {
                node: 0,
                tier: 0,
                width: 1,
                seq: 0,
            },
            Inventory::new(10),
            Inventory::new(10),
        );
        for item in [3, 5, 8] {
            m.input.insert(item, stock % 4);
            stock /= 4;
        }
        let expected = s.recipes.iter().find_map(|r| {
            let n = fit(&m, r);
            (n > 0).then(|| (r.clone(), n))
        });
        assert_eq!(s.select(&m, &Default::default()), expected);
    }
}

#[test]
fn mixed_and_fluid_only_candidates_keep_priority_and_limit() {
    let mut station = Station::default();
    for (id, inputs, fluid) in [(0, vec![(2, 2)], 7), (1, vec![], 7), (2, vec![(2, 1)], 8)] {
        station.push(Recipe {
            id,
            min_tier: 0,
            inputs,
            outputs: vec![],
            modes: vec![Mode {
                duration_ms: 10,
                power: 1,
            }],
            fluids: mw_machine::FluidIo {
                inputs: vec![(fluid, 2)],
                ..Default::default()
            },
        });
    }
    let select = |items, fluid, amount| {
        let mut m = Machine::new(
            0,
            1,
            Port {
                node: 0,
                tier: 0,
                width: 1,
                seq: 0,
            },
            Inventory::new(50),
            Inventory::new(10),
        )
        .with_tanks(&[5000], &[]);
        m.input.insert(2, items);
        m.tanks_in[0].write().unwrap().fill(fluid, amount).unwrap();
        station
            .select(&m, &Default::default())
            .map(|(r, n)| (r.id, n))
    };
    assert_eq!(select(7, 7, 10), Some((0, 3)));
    assert_eq!(select(1, 7, 4000), Some((1, 1000)));
    assert_eq!(select(7, 8, 5), Some((2, 2)));
    assert_eq!(select(9, 9, 10), None);
    assert_eq!(select(9, 7, 1), None);
}
