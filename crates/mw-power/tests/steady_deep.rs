//! 主干很长的树缺电时：名单和流量与完整求解相同，停电原因按“名单都分完之后再要一份”核对。
#[allow(dead_code)]
mod common;
use common::forests::*;
use common::*;
use mw_power::*;

/// 每次多长一截主干，旁边随机挂短枝；`trunk` 决定深度。电缆粗细常有相同，也有断流的。
fn comb(rng: &mut Rng, trunk: usize, twigs: usize, sources: usize) -> Grid {
    let mut links = Vec::new();
    let nodes = trunk + twigs;
    for b in 1..nodes {
        let a = if b < trunk { b - 1 } else { rng.pick(b) };
        // 断流的只有几处，免得把长主干切成许多短截。
        let capacity = match rng.pick(nodes) {
            0..=2 => 0,
            n if n % 4 == 0 => 90,
            _ => 60 + rng.below(400),
        };
        links.push(cable(a, b, 0, capacity));
    }
    let list = (0..sources).map(|i| {
        let rank = rng.below(3) as u8;
        free(rng.pick(nodes), 0, 4, i as u32, rank, 3 + rng.below(12))
    });
    let mut grid = Grid::new(GridSpec {
        nodes,
        links,
        sources: list.collect(),
        stores: vec![],
    });
    for i in 0..sources {
        let most = grid.spec().sources[i].max_output;
        grid.set_free_output(i, rng.below(most + 1));
    }
    grid
}

/// 流量和名单与完整求解逐项相同；每份没电的申请，原因等于名单在先、它排最后时的原因。
fn check(kept: &mut SteadyFlow, grid: &Grid, loads: &[LoadReq], sampled: usize) -> [usize; 2] {
    let result = kept.allocate(grid, &FlowAllocator, loads, &Serial);
    let fresh = SteadyFlow::default().allocate(grid, &FlowAllocator, loads, &Serial);
    assert_eq!(result, fresh);
    let full = grid.dispatch(loads);
    assert_eq!(granted(&result), granted(&full));
    assert_eq!(result.source_out, full.source_out);
    assert_eq!(result.store_out, full.store_out);
    assert_eq!(result.store_in, full.store_in);
    assert_eq!(result.link_used, full.link_used);

    let served = |i: &usize| result.loads[*i].wait == Wait::None;
    let list: Vec<_> = (0..loads.len()).filter(served).collect();
    let mut seen = [0; 2];
    let short = (0..loads.len()).filter(|i| !served(i));
    for i in short.take(sampled) {
        let mut queue: Vec<_> = list.iter().map(|&j| loads[j]).collect();
        queue.push(loads[i]);
        (0..).zip(&mut queue).for_each(|(id, load)| load.id = id);
        let last = grid.dispatch(&queue).loads.pop().unwrap();
        assert_eq!(result.loads[i].wait, last.wait, "第 {i} 份");
        seen[usize::from(matches!(last.wait, Wait::Link(_)))] += 1;
    }
    seen
}

fn requests(rng: &mut Rng, nodes: usize, count: usize) -> Vec<LoadReq> {
    (0..count)
        .map(|i| load(i, rng.pick(nodes), 0, 4, 1 + rng.below(16)))
        .collect()
}

fn run(trunk: usize, twigs: usize, seeds: u64, sampled: usize) {
    let mut seen = [0; 2];
    for seed in 1..=seeds {
        let mut rng = Rng(seed * 0x9e37_79b9);
        let mut grid = comb(&mut rng, trunk, twigs, 90);
        let mut kept = SteadyFlow::default();
        let mut loads = requests(&mut rng, trunk + twigs, 160);
        for _ in 0..4 {
            let got = check(&mut kept, &grid, &loads, sampled);
            (0..2).for_each(|k| seen[k] += got[k]);
            // 一批换到队尾，再停几台电源。
            loads.rotate_left(1 + rng.pick(30));
            (0..).zip(&mut loads).for_each(|(id, load)| load.id = id);
            grid.set_free_output(rng.pick(90), 0);
        }
    }
    assert!(seen.iter().all(|&n| n > 20), "两种原因都要出现：{seen:?}");
}

#[test]
fn long_trunks_serve_the_same_list_when_short() {
    run(1400, 300, 5, 8);
}

/// 浅树走同一套查原因的办法，便宜得多，多跑一些。
#[test]
fn shallow_trees_name_the_same_reasons() {
    run(60, 90, 60, 60);
}

/// 片区由一段细电缆接到主干，里面全是次序靠后的小电源，主干上有富余。
/// 大负载要不下来，小电源就都剩着：原因要越过它们，找到主干上那个更早的。
#[test]
fn big_loads_look_past_many_small_leftovers() {
    let (trunk, nodes) = (20, 70);
    let mut seen = [0; 2];
    for seed in 1..=60 {
        let mut rng = Rng(seed * 0x5bd1_e995);
        let link = |b: usize, rng: &mut Rng| match b.checked_sub(trunk) {
            None => cable(rng.pick(b), b, 0, 900),
            Some(0) => cable(rng.pick(trunk), b, 0, 1 + rng.below(9)),
            Some(k) => cable(b - 1 - rng.pick(k), b, 0, 8 + rng.below(90)),
        };
        let links = (1..nodes).map(|b| link(b, &mut rng)).collect();
        let sources = (0..100u32).map(|i| match i {
            0..20 => free(rng.pick(trunk), 0, 4, i, rng.below(2) as u8, 30),
            _ => free(
                trunk + rng.pick(nodes - trunk),
                0,
                4,
                i,
                1 + rng.below(2) as u8,
                3,
            ),
        });
        let mut grid = Grid::new(GridSpec {
            nodes,
            links,
            sources: sources.collect(),
            stores: vec![],
        });
        for i in 0..100 {
            let most = grid.spec().sources[i].max_output;
            grid.set_free_output(i, most - rng.below(3));
        }
        let ask = |i| match i % 3 {
            0 => load(i, rng.pick(nodes), 0, 4, 1 + rng.below(9)),
            _ => load(
                i,
                trunk + rng.pick(nodes - trunk),
                0,
                64,
                80 + rng.below(90),
            ),
        };
        let loads: Vec<_> = (0..60).map(ask).collect();
        let got = check(&mut SteadyFlow::default(), &grid, &loads, 60);
        (0..2).for_each(|k| seen[k] += got[k]);
    }
    assert!(seen[1] > 1000, "要有卡在细电缆上的：{seen:?}");
}
