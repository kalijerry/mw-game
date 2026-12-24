//! 从 `trunk` 拆出：`compare_bfs`、`seeded_forests_with_shared_ports_and_changing_priorities`、`one_generator_per_machine_uses_the_first_sources_up_to_the_cable_limit`。

use super::*;

// Append self-loops to force cyclic fallback on every island. BFS always
// skips its current node, so edge order, bottleneck indices and tiers survive.
pub(super) fn compare_bfs(grid: &Grid, loads: &[LoadReq]) {
    let mut cyclic = grid.clone();
    let mut links = grid.spec().links.clone();
    let nodes = grid.spec().nodes;
    let original = links.len();
    links.extend((0..nodes).map(|n| cable(n, n, MAX_TIER, 0)));
    cyclic.set_network(nodes, links);
    for allocator in [&GreedyAllocator as &dyn Allocator, &FlowAllocator] {
        let mut expected = cyclic.allocate(allocator, loads);
        assert!(expected.link_used[original..].iter().all(|&v| v == 0));
        expected.link_used.truncate(original);
        assert_eq!(grid.allocate(allocator, loads), expected);
    }
}

#[test]
fn seeded_forests_with_shared_ports_and_changing_priorities() {
    let mut trace = 0;
    let mut seed = 1049_u64;
    let mut draw = |bound: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize % bound
    };
    for nodes in 2..=35 {
        for _ in 0..6 {
            let mut spec = GridSpec {
                nodes,
                ..GridSpec::default()
            };
            for i in 1..nodes {
                if draw(8) == 0 {
                    continue;
                }
                let p = draw(i);
                let (a, b) = if draw(2) == 0 { (i, p) } else { (p, i) };
                spec.links.push(cable(a, b, 1, draw(40) as u64));
            }
            for i in 0..2 + draw(nodes) {
                spec.sources
                    .push(free(draw(nodes), 1, 1, i as u32, draw(3) as u8, 30));
            }
            let mut grid = Grid::new(spec);
            for i in 0..grid.spec().sources.len() {
                grid.set_free_output(i, draw(40) as u64);
            }
            let mut loads: Vec<_> = (0..nodes * 2)
                .map(|i| {
                    let mut req = load(i, draw(nodes), 1, 1, draw(35) as u64);
                    req.port.seq = 100 + draw(3) as u32;
                    req
                })
                .collect();
            compare_bfs(&grid, &loads);
            step(&mut grid, &loads, &mut trace);
            loads.rotate_left(draw(nodes));
            grid.set_free_output(0, 0);
            compare_bfs(&grid, &loads);
            step(&mut grid, &loads, &mut trace);
        }
    }
    assert_eq!(trace, 0xd6c3_3df4_6119_93dd);
}

#[test]
fn one_generator_per_machine_uses_the_first_sources_up_to_the_cable_limit() {
    const N: usize = 120;
    let mut grid = Grid::new(GridSpec {
        nodes: N,
        links: (1..N).map(|i| cable(i - 1, i, 1, 60)).collect(),
        sources: (0..N)
            .map(|i| Source {
                kind: SourceKind::Fuel,
                ..free(i, 1, 1, i as u32, 3, 30)
            })
            .collect(),
        stores: vec![],
    });
    for i in 0..N {
        grid.add_fuel(i, 600);
    }
    let loads: Vec<_> = (0..N).map(|i| load(i, i, 1, 1, 20)).collect();
    let a = grid.dispatch(&loads);
    assert_eq!(granted(&a), vec![20; N]);
    // Six generators each export ten. Once the trunk carries sixty, the
    // middle sources can only replace local demand. The last three are idle.
    assert_eq!(a.source_out[..6], [30; 6]);
    assert_eq!(a.source_out[6..N - 3], [20; N - 9]);
    assert_eq!(a.source_out[N - 3..], [0; 3]);
    assert_eq!(a.link_used[..5], [10, 20, 30, 40, 50]);
    assert_eq!(a.link_used[5..N - 3], [60; N - 8]);
    assert_eq!(a.link_used[N - 3..], [40, 20]);
}
