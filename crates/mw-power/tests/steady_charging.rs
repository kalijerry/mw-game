//! 没有机器要电、只有电池在充电时：结果与完整求解逐项相同，而且不必真的去做完整求解。
#[allow(dead_code)]
mod common;
use common::forests::*;
use common::*;
use mw_power::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// 与 [`FlowAllocator`] 完全相同，另记被叫了几次。
#[derive(Default)]
struct Counted(AtomicUsize);

impl Counted {
    fn calls(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

impl Allocator for Counted {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        self.0.fetch_add(1, Ordering::Relaxed);
        FlowAllocator.allocate(input)
    }
    fn supports_scheduled_flow(&self) -> bool {
        true
    }
    fn supports_ranked_trees(&self) -> bool {
        true
    }
}

fn check(kept: &mut SteadyFlow, grid: &Grid, by: &Counted) -> Allocation {
    let result = kept.allocate(grid, by, &[], &Serial);
    assert_eq!(result, grid.dispatch(&[]));
    result
}

/// 一片光伏加一排电池，中间是有分岔的电缆，粗细不一。`trunk` 之内是一条长主干。
fn field(rng: &mut Rng, nodes: usize, trunk: usize, sources: usize, stores: usize) -> Grid {
    let links = (1..nodes)
        .map(|b| {
            let a = if b < trunk { b - 1 } else { rng.pick(b) };
            cable(a, b, 0, [0, 9, 40, 40, 300, 300, 300][rng.pick(7)])
        })
        .collect();
    let mut panel = |i| {
        let mut s = free(rng.pick(nodes), 0, 4, i as u32, rng.below(3) as u8, 9);
        if rng.below(5) == 0 {
            s.kind = SourceKind::Fuel;
        }
        s
    };
    let sources = (0..sources).map(&mut panel).collect();
    let batteries = (0..stores).map(|i| {
        let mode = [ChargeMode::Any, ChargeMode::FreeOnly][rng.pick(2)];
        let mut s = store(rng.pick(nodes), 0, 1 + rng.below(4) as u8, 1, 0, mode);
        s.port.seq = 5000 + i as u32;
        s
    });
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources,
        stores: batteries.collect(),
    });
    refill(rng, &mut grid);
    grid
}

#[test]
fn charging_alone_matches_the_full_solver() {
    let mut charged = 0;
    for seed in 1..=60 {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed));
        let (nodes, trunk) = match seed % 10 {
            0 => (1700, 1500),
            _ => (60 + rng.pick(200), 20),
        };
        // 前后跨过“电源至少 64 个”的门槛。
        let sources = [30, 90, 200][rng.pick(3)];
        let count = 1 + rng.pick(12);
        let mut grid = field(&mut rng, nodes, trunk, sources, count);
        let mut kept = SteadyFlow::default();
        let by = Counted::default();
        for _ in 0..12 {
            let result = check(&mut kept, &grid, &by);
            charged += usize::from(result.store_in.iter().any(|&p| p > 0));
            match rng.below(4) {
                0 => refill(&mut rng, &mut grid),
                1 => grid.change_one_panel(&mut rng),
                _ => grid.advance(&result, 1 + rng.below(400)),
            }
            // 中间插进几份申请再撤掉，留下的结果不能串。
            if rng.below(3) == 0 {
                let loads: Vec<_> = (0..5).map(|i| load(i, rng.pick(nodes), 0, 4, 4)).collect();
                let mixed = kept.allocate(&grid, &by, &loads, &Serial);
                let full = grid.dispatch(&loads);
                assert_eq!(granted(&mixed), granted(&full));
                assert_eq!(mixed.store_in, full.store_in);
                assert_eq!(mixed.source_out, full.source_out);
            }
        }
    }
    assert!(charged > 300, "多数时候要真的在充电：{charged}");
}

trait Sun {
    fn change_one_panel(&mut self, rng: &mut Rng);
}

impl Sun for Grid {
    /// 换一块光伏板的出力。
    fn change_one_panel(&mut self, rng: &mut Rng) {
        let id = rng.pick(self.spec().sources.len());
        if self.spec().sources[id].kind == SourceKind::Free {
            self.set_free_output(id, rng.below(10));
        }
    }
}

/// 同一张电网，电池大得多，半满。
fn roomy(grid: &Grid, rng: &mut Rng) -> Grid {
    let mut spec = grid.spec().clone();
    spec.stores.iter_mut().for_each(|s| s.capacity *= 1000);
    let mut next = Grid::new(spec);
    refill(rng, &mut next);
    for i in 0..next.spec().stores.len() {
        next.set_stored(i, 500_000);
    }
    next
}

/// 主干上每段都挂很多分支，电缆不断充满，电网一块块断开：断开的先后不能影响结果。
#[test]
fn crowded_trunks_split_as_cables_fill() {
    let mut full = 0;
    for seed in 1..=40 {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d_u64.wrapping_mul(seed));
        let (trunk, twigs) = [(6, 25), (40, 9), (150, 2)][rng.pick(3)];
        let nodes = trunk * (twigs + 1);
        let mut spec = field(&mut rng, nodes, trunk, 300, 20).spec().clone();
        for (at, link) in spec.links.iter_mut().enumerate().skip(trunk - 1) {
            link.a = (at + 1 - trunk) / twigs;
        }
        // 主干各段粗细不一，好让它分几次断。
        for link in &mut spec.links[..trunk - 1] {
            link.capacity = [60, 150, 400][rng.pick(3)];
        }
        let mut grid = roomy(&Grid::new(spec), &mut rng);
        let (mut kept, by) = (SteadyFlow::default(), Counted::default());
        for _ in 0..6 {
            let result = check(&mut kept, &grid, &by);
            let used = grid.spec().links.iter().zip(&result.link_used);
            full += used.filter(|(l, &u)| u > 0 && u == l.capacity).count();
            refill(&mut rng, &mut grid);
        }
        assert_eq!(by.calls(), 0);
    }
    assert!(full > 1000, "要有很多电缆充满：{full}");
}

/// 几千块光伏板给上百台电池充电，逐台逐块去问要两三秒，所以不许落回完整求解。
#[test]
fn a_solar_field_never_asks_the_full_solver() {
    let mut rng = Rng(11);
    let mut grid = roomy(&field(&mut rng, 1200, 40, 3000, 120), &mut rng);
    let (mut kept, by) = (SteadyFlow::default(), Counted::default());
    for step in 0..20 {
        let result = kept.allocate(&grid, &by, &[], &Serial);
        assert!(result.store_in.iter().any(|&p| p > 0), "{step}");
        grid.advance(&result, 50);
        if step % 5 == 0 {
            grid.change_one_panel(&mut rng);
        }
    }
    check(&mut kept, &grid, &by);
    assert_eq!(by.calls(), 0);
}

/// 有环的电网只能整张求解，但电池只要还远没满，下一拍就沿用。
#[test]
fn a_ring_is_solved_once_while_batteries_have_room() {
    let mut rng = Rng(5);
    let tree = field(&mut rng, 80, 20, 100, 6);
    let mut spec = tree.spec().clone();
    spec.links.push(cable(0, 79, 0, 300));
    let mut grid = roomy(&Grid::new(spec), &mut rng);
    let (mut kept, by) = (SteadyFlow::default(), Counted::default());
    for _ in 0..10 {
        let result = kept.allocate(&grid, &by, &[], &Serial);
        assert_eq!(result, grid.dispatch(&[]));
        grid.advance(&result, 1);
    }
    assert_eq!(by.calls(), 1);
}
