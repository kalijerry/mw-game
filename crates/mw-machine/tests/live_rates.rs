//! 在线排产在 1/2/4/8 线程与 20/60/120 Hz 步长下的状态摘要逐位一致性检查。

use mw_machine::*;
use mw_power::*;
use std::sync::Arc;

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

fn recipe(id: usize) -> Recipe {
    Recipe {
        id: id as u32,
        min_tier: 0,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: FluidIo::default(),
        modes: vec![Mode {
            duration_ms: 200 + (id as u64 % 5) * 50,
            power: 10,
        }],
    }
}

fn build_factory() -> Factory {
    let rows = 8;
    let per_row = 128;
    let nodes = rows * per_row;
    let mut links = Vec::new();
    let mut sources = Vec::new();
    let mut stores = Vec::new();
    for r in 0..rows {
        let head = r * per_row;
        if r > 0 {
            links.push(Link {
                a: (r - 1) * per_row,
                b: head,
                kind: LinkKind::Cable { rated_tier: 2 },
                capacity: 100_000,
            });
        }
        for c in 1..per_row {
            links.push(Link {
                a: head + c - 1,
                b: head + c,
                kind: LinkKind::Cable { rated_tier: 2 },
                capacity: 100_000,
            });
        }
        for s in 0..9 {
            sources.push(Source {
                port: Port {
                    node: head + s * 10,
                    tier: 2,
                    width: 4,
                    seq: (r * 9 + s) as u32,
                },
                kind: SourceKind::Free,
                priority: 0,
                max_output: 120,
            });
        }
        stores.push(Store {
            port: Port {
                node: head + 5,
                tier: 2,
                width: 4,
                seq: 10_000 + r as u32,
            },
            capacity: 200_000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 1,
            shared: None,
        });
    }
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores,
    });
    for i in 0..grid.spec().sources.len() {
        grid.set_free_output(i, 120);
    }
    let mut plant = Plant::new(grid, Box::new(FlowAllocator));
    for id in 0..640 {
        let mut m = Machine::new(
            2,
            1,
            Port {
                node: id % nodes,
                tier: 2,
                width: 1,
                seq: 20_000 + id as u32,
            },
            Inventory::new(100),
            Inventory::new(100),
        );
        m.input.insert(1, 40);
        plant.add_machine(m);
    }
    Factory::new(plant)
}

fn digest(factory: &Factory) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mix = |h: &mut u64, v: u64| {
        for b in v.to_le_bytes() {
            *h = (*h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    };
    mix(&mut h, factory.plant.now_ms());
    for i in 0..factory.plant.grid().spec().stores.len() {
        mix(&mut h, factory.plant.grid().stored(i));
    }
    for id in 0..factory.plant.next_machine_id() {
        let m = factory.plant.machine(id);
        mix(&mut h, m.energy_used());
        mix(&mut h, u64::from(m.input.count(1)));
        mix(&mut h, u64::from(m.output.count(2)));
        mix(&mut h, m.remaining_batches());
        mix(&mut h, m.capture().next_seq);
    }
    h
}

fn run_schedule(threads: usize, hz: u64) -> u64 {
    let mut factory = build_factory();
    let pool = ScopedPool(threads);
    let orders: Arc<OrderSelector> = Arc::new(|id, m| {
        (m.input.count(1) > 0 && m.remaining_batches() == 0).then(|| (recipe(id), 1))
    });
    let mut now = 0u64;
    let mut tick = 0u64;
    while now < 1_000 {
        tick += 1;
        let next = (tick * 1_000 / hz).min(1_000);
        now = next;
        factory.tick_indexed(now, &pool, &orders, |_| {}).unwrap();
    }
    digest(&factory)
}

#[test]
fn live_scheduler_digest_matches_across_threads_and_rates() {
    let expected = run_schedule(1, 20);
    for hz in [20, 60, 120] {
        for th in [1, 2, 4, 8] {
            assert_eq!(run_schedule(th, hz), expected, "hz={hz} threads={th}");
        }
    }
}
