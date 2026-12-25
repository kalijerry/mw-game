//! 验证 `tick_indexed` 在 20/60/120 Hz 不同步长切分下得到逐位一致的工业状态与供电结果。

use mw_machine::{Factory, Inventory, Machine, Mode, OrderSelector, Plant, Recipe};
use mw_power::{
    FlowAllocator, Grid, GridSpec, Link, LinkKind, PageExecutor, Port, Source, SourceKind,
};
use std::sync::Arc;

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

fn build_factory() -> Factory {
    let nodes = 130usize;
    let mut links = Vec::new();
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
            port: Port {
                node: i * 2,
                tier: 5,
                width: 10,
                seq: 0,
            },
            priority: 0,
            max_output: 100,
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
        grid.add_fuel(i, if i % 4 == 0 { 0 } else { 5_000_000 });
    }
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 250,
            power: 20,
        }],
    };
    for i in 0..nodes {
        let mut m = Machine::new(
            5,
            1,
            Port {
                node: i,
                tier: 5,
                width: 1,
                seq: i as u32 + 1,
            },
            Inventory::new(100),
            Inventory::new(100),
        );
        m.input.insert(1, 20);
        m.set_order(recipe.clone(), 20, 0).unwrap();
        plant.add_machine(m);
    }
    Factory::new(plant)
}

fn run_with_pattern(pattern: &[u64], end_ms: u64) -> Factory {
    let mut factory = build_factory();
    let orders: Arc<OrderSelector> = Arc::new(|_, _| None);
    let mut now = 0u64;
    let mut idx = 0usize;
    while now < end_ms {
        now = (now + pattern[idx % pattern.len()]).min(end_ms);
        idx += 1;
        factory.tick_indexed(now, &Serial, &orders, |_| {}).unwrap();
    }
    factory
}

#[test]
fn live_schedule_matches_across_20_60_120_hz() {
    let end_ms = 2_000;
    let hz20 = run_with_pattern(&[50], end_ms);
    let hz60 = run_with_pattern(&[16, 17, 17], end_ms);
    let hz120 = run_with_pattern(&[8, 8, 9], end_ms);
    assert_eq!(hz20.plant.flows(), hz60.plant.flows());
    assert_eq!(hz20.plant.flows(), hz120.plant.flows());
    for i in 0..130 {
        assert_eq!(
            *hz20.plant.machine(i),
            *hz60.plant.machine(i),
            "60Hz id={i}"
        );
        assert_eq!(
            *hz20.plant.machine(i),
            *hz120.plant.machine(i),
            "120Hz id={i}"
        );
    }
}
