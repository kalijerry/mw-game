//! 回归测试：密封页就地晋升已批开工项、静态拓扑拒绝与并发/步长确定性。

use mw_machine::{Factory, Inventory, Machine, Mode, OrderSelector, Plant, Recipe};
use mw_power::{
    FlowAllocator, Grid, GridSpec, Link, LinkKind, PageExecutor, Port, Source, SourceKind,
    TermStatus, Wait,
};
use std::sync::Arc;

struct Threaded(usize);

impl PageExecutor for Threaded {
    fn for_each<T: Send, F: Fn(usize, &mut [T]) + Sync + Send>(
        &self,
        data: &mut [T],
        size: usize,
        f: F,
    ) {
        if self.0 <= 1 || data.len() <= size {
            for (i, chunk) in data.chunks_mut(size).enumerate() {
                f(i * size, chunk);
            }
            return;
        }
        let chunks: Vec<(usize, &mut [T])> = data
            .chunks_mut(size)
            .enumerate()
            .map(|(i, c)| (i * size, c))
            .collect();
        let workers = self.0.min(chunks.len());
        let mut buckets: Vec<Vec<(usize, &mut [T])>> = (0..workers).map(|_| Vec::new()).collect();
        for (idx, item) in chunks.into_iter().enumerate() {
            buckets[idx % workers].push(item);
        }
        let visit = &f;
        std::thread::scope(|scope| {
            for bucket in buckets {
                scope.spawn(move || {
                    for (base, slice) in bucket {
                        visit(base, slice);
                    }
                });
            }
        });
    }
}

fn build_multi_page_factory(conflicting_port: bool) -> (Factory, usize) {
    let machines = 320usize;
    let ov_node = machines;
    let fork_leaf = machines + 1;
    let mut links = Vec::with_capacity(machines + 1);
    for i in 1..machines {
        links.push(Link {
            a: i - 1,
            b: i,
            capacity: 100_000,
            kind: LinkKind::Cable { rated_tier: 5 },
        });
    }
    links.push(Link {
        a: machines - 1,
        b: ov_node,
        capacity: 100_000,
        kind: LinkKind::Cable { rated_tier: 5 },
    });
    links.push(Link {
        a: 1,
        b: fork_leaf,
        capacity: 100_000,
        kind: LinkKind::Cable { rated_tier: 5 },
    });
    let sources: Vec<_> = (0..64)
        .map(|i| Source {
            port: Port {
                node: i * 4,
                tier: 5,
                width: 10,
                seq: 0,
            },
            priority: 0,
            max_output: 10_000,
            kind: SourceKind::Fuel,
        })
        .collect();
    let mut grid = Grid::new(GridSpec {
        nodes: machines + 2,
        links,
        sources,
        stores: Vec::new(),
    });
    for i in 0..64 {
        grid.add_fuel(i, 50_000_000);
    }
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    let fast = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 200,
            power: 10,
        }],
    };
    let slow = Recipe {
        id: 2,
        min_tier: 0,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 350,
            power: 15,
        }],
    };
    let narrow_cap = Port {
        node: 0,
        tier: 5,
        width: 1,
        seq: 0,
    }
    .capacity();
    for i in 0..machines {
        let (node, seq, width, recipe) = if conflicting_port && i == 0 {
            (
                1,
                999,
                1,
                Recipe {
                    modes: vec![Mode {
                        duration_ms: 200,
                        power: narrow_cap,
                    }],
                    ..fast.clone()
                },
            )
        } else if conflicting_port && i == 1 {
            (
                1,
                999,
                10,
                Recipe {
                    modes: vec![Mode {
                        duration_ms: 200,
                        power: 2,
                    }],
                    ..fast.clone()
                },
            )
        } else if i % 2 == 0 {
            (i, i as u32 + 1, 2, fast.clone())
        } else {
            (i, i as u32 + 1, 2, slow.clone())
        };
        let mut m = Machine::new(
            5,
            1,
            Port {
                node,
                tier: 5,
                width,
                seq,
            },
            Inventory::new(200),
            Inventory::new(200),
        );
        m.input.insert(1, 30);
        m.set_order(recipe, 30, 0).unwrap();
        plant.add_machine(m);
    }
    let mut ov = Machine::new(
        1,
        1,
        Port {
            node: ov_node,
            tier: 1,
            width: 2,
            seq: 5_000,
        },
        Inventory::new(200),
        Inventory::new(200),
    );
    ov.input.insert(1, 10);
    ov.set_order(fast, 10, 0).unwrap();
    plant.add_machine(ov);
    (Factory::new(plant), machines + 1)
}

fn run_indexed(conflicting: bool, pattern: &[u64], threads: usize, end_ms: u64) -> Factory {
    let (mut f, _) = build_multi_page_factory(conflicting);
    let orders: Arc<OrderSelector> = Arc::new(|_, _| None);
    let exec = Threaded(threads);
    let mut now = 0u64;
    let mut idx = 0usize;
    while now < end_ms {
        now = (now + pattern[idx % pattern.len()]).min(end_ms);
        idx += 1;
        f.tick_indexed(now, &exec, &orders, |_| {}).unwrap();
    }
    f
}

fn run_reference(conflicting: bool, pattern: &[u64], end_ms: u64) -> Factory {
    let (mut f, _) = build_multi_page_factory(conflicting);
    let mut now = 0u64;
    let mut idx = 0usize;
    while now < end_ms {
        now = (now + pattern[idx % pattern.len()]).min(end_ms);
        idx += 1;
        f.tick_with_orders(now, |_, _| None).unwrap();
    }
    f
}

fn assert_equal(a: &Factory, b: &Factory, count: usize, label: &str) {
    assert_eq!(a.plant.flows(), b.plant.flows(), "{label}: flows");
    for id in 0..count {
        assert_eq!(
            *a.plant.machine(id),
            *b.plant.machine(id),
            "{label}: machine {id}"
        );
    }
}

#[test]
fn promoted_sealed_pages_match_reference_across_threads_and_rates() {
    let end_ms = 1_500;
    let count = 321;
    let reference = run_reference(false, &[50], end_ms);
    let ov_load = reference.plant.flows().loads.last().unwrap();
    assert_eq!(ov_load.wait, Wait::Status(TermStatus::Overvoltage));
    assert_eq!(ov_load.granted, 0);

    for threads in [1, 2, 4, 8] {
        let got = run_indexed(false, &[50], threads, end_ms);
        assert_equal(&reference, &got, count, &format!("threads={threads}"));
    }
    let hz60 = run_indexed(false, &[16, 17, 17], 4, end_ms);
    let hz120 = run_indexed(false, &[8, 8, 9], 4, end_ms);
    assert_equal(&reference, &hz60, count, "60Hz");
    assert_equal(&reference, &hz120, count, "120Hz");
}

#[test]
fn promoted_fast_path_skips_when_shared_port_capacities_differ() {
    let end_ms = 1_000;
    let count = 321;
    let reference = run_reference(true, &[50], end_ms);
    for threads in [1, 4] {
        let got = run_indexed(true, &[50], threads, end_ms);
        assert_equal(&reference, &got, count, &format!("conflict t={threads}"));
    }
}
