//! 覆盖 `mw-pathfind` 中 `graph`、`cache`、`fastest`、`quota`、`reroute` 与 `supply` 的接线集成测试。

use mw_coord::Coord;
use mw_pathfind::{
    choose_sink, maintain_request, nearest_accepting, plan_supply, route, route_astar, search,
    sink_room, Cell, Graph, Quota, RouteCache, Sink, Source,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct MapGraph {
    nodes: BTreeMap<Cell, (u32, u32)>,
    edges: BTreeMap<Cell, Vec<Cell>>,
    version: u64,
    local_min: Option<u32>,
    reverse_neighbors: bool,
}

impl MapGraph {
    fn set(&mut self, cell: Cell, ms: u32, pkt: u32) {
        self.nodes.insert(cell, (ms, pkt));
    }
    fn bidir(&mut self, a: Cell, b: Cell) {
        self.dir(a, b);
        self.dir(b, a);
    }
    fn dir(&mut self, from: Cell, to: Cell) {
        let list = self.edges.entry(from).or_default();
        if !list.contains(&to) {
            list.push(to);
        }
    }
    fn chain(&mut self, cells: &[Cell], ms: u32, pkt: u32) {
        cells.iter().for_each(|&v| self.set(v, ms, pkt));
        cells.windows(2).for_each(|w| self.bidir(w[0], w[1]));
    }
}

impl Graph for MapGraph {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        if let Some(list) = self.edges.get(&c) {
            if self.reverse_neighbors {
                out.extend(list.iter().rev().copied());
            } else {
                out.extend(list.iter().copied());
            }
        }
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        self.nodes.get(&c).map(|n| n.0)
    }
    fn packet(&self, c: Cell) -> u32 {
        self.nodes.get(&c).map_or(0, |n| n.1)
    }
    fn local_min_ms(&self) -> Option<u32> {
        self.local_min
    }
    fn version(&self) -> u64 {
        self.version
    }
}

fn c(x: Coord, y: Coord) -> Cell {
    [x, y, 0]
}

#[test]
fn graph_cache_invalidation_and_reroute_follow_edits_and_packet_width() {
    let (start, fmid, fsink) = (c(0, 0), c(1, 0), c(2, 0));
    let (smid_a, smid_b, ssink, far) = (c(0, 1), c(1, 1), c(2, 1), c(100, 100));
    let mut g = MapGraph {
        local_min: Some(10),
        version: 1,
        ..MapGraph::default()
    };
    g.chain(&[start, fmid, fsink], 10, 8);
    g.chain(&[start, smid_a, smid_b, ssink], 20, 8);
    g.set(start, 10, 8);
    g.set(far, 10, 8);
    let accepts = |v: Cell| v == fsink || v == ssink;
    let mut cache = RouteCache::new(4);

    assert_eq!(nearest_accepting(&g, start, 8, &accepts).unwrap().0, fsink);
    let fast = Some(vec![start, fmid, fsink]);
    assert_eq!(cache.route(&g, start, fsink, 8), fast);
    assert_eq!(cache.tree(&g, start, 8).time(fsink), Some(30));

    // 无关远端区块变更不应使已缓存的路径失效
    g.set(far, 50, 8);
    cache.invalidate(&[far]);
    assert_eq!(cache.route(&g, start, fsink, 8), fast);
    assert_eq!(cache.tree(&g, start, 8).time(fsink), Some(30));
    assert_eq!(cache.hits(), 2);

    // 切断快线并显式失效后，树、单路径与重选接收端都应切到备线
    g.nodes.remove(&fmid);
    cache.invalidate(&[fmid]);
    assert_eq!(cache.route(&g, start, fsink, 8), None);
    let slow = Some(vec![start, smid_a, smid_b, ssink]);
    assert_eq!(cache.tree(&g, start, 8).path(ssink), slow);
    assert_eq!(nearest_accepting(&g, start, 8, &accepts).unwrap().0, ssink);
    // 不可达结果也应被缓存命中，直到版本号变更触发全量失效
    assert_eq!(cache.route(&g, start, fsink, 8), None);
    assert_eq!(cache.hits(), 3);

    // 以更窄载荷宽度重开快线且仅递增版本号，验证旧缓存全部作废
    g.set(fmid, 10, 4);
    g.version += 1;
    assert_eq!(cache.route(&g, start, fsink, 8), None);
    assert_eq!(cache.route(&g, start, fsink, 4), fast);
    assert_eq!(nearest_accepting(&g, start, 8, &accepts).unwrap().0, ssink);
    assert_eq!(nearest_accepting(&g, start, 4, &accepts).unwrap().0, fsink);
}

#[test]
fn cache_lru_eviction_and_zero_capacity_agree_with_direct_search() {
    let mut g = MapGraph::default();
    g.chain(&[c(0, 0), c(1, 0), c(2, 0), c(3, 0)], 10, 8);
    let mut lru = RouteCache::new(2);
    let r01 = lru.route(&g, c(0, 0), c(1, 0), 8);
    let r02 = lru.route(&g, c(0, 0), c(2, 0), 8);
    assert_eq!(r01, route(&g, c(0, 0), c(1, 0), 8));
    assert_eq!(r02, route(&g, c(0, 0), c(2, 0), 8));
    // 访问较早的 r01 刷新热度，插入第三条时淘汰 r02
    assert_eq!(lru.route(&g, c(0, 0), c(1, 0), 8), r01);
    let r03 = route(&g, c(0, 0), c(3, 0), 8);
    assert_eq!(lru.route(&g, c(0, 0), c(3, 0), 8), r03);
    assert_eq!(lru.route(&g, c(0, 0), c(1, 0), 8), r01);
    assert_eq!(lru.hits(), 2);
    assert_eq!(lru.route(&g, c(0, 0), c(2, 0), 8), r02);
    assert_eq!(lru.hits(), 2);

    let mut none = RouteCache::new(0);
    let direct = search(&g, c(0, 0), 8);
    let t = none.tree(&g, c(0, 0), 8);
    assert_eq!(
        (t.time(c(3, 0)), t.path(c(3, 0))),
        (direct.time(c(3, 0)), direct.path(c(3, 0)))
    );
    assert_eq!(none.route(&g, c(0, 0), c(3, 0), 8), r03);
    assert_eq!(none.hits(), 0);
}

#[test]
fn fastest_route_quota_and_sink_selection_preserve_room_conservation() {
    let (source, sink_hi, sink_lo, item) = (c(0, 0), c(2, 0), c(0, 2), 42u32);
    let mut g = MapGraph::default();
    g.chain(&[source, c(1, 0), sink_hi], 15, 4);
    g.chain(&[source, c(0, 1), sink_lo], 10, 8);
    let mut cache = RouteCache::new(4);
    let mut quota = Quota::default();
    let targets = [(1u32, sink_hi, 30u32, 8u32, 2u32), (2, sink_lo, 10, 10, 1)];
    let mut dispatched = Vec::new();

    for packet in [4u32; 6] {
        let sinks: Vec<Sink> = targets
            .iter()
            .filter_map(|&(id, cell, priority, limit, stock)| {
                let path = cache.route(&g, source, cell, packet)?;
                let cost = path.iter().map(|&n| u64::from(g.nodes[&n].0)).sum();
                let room = limit.saturating_sub(stock);
                let in_flight = quota.committed(id, item);
                Some(Sink {
                    id,
                    priority,
                    cost,
                    room,
                    in_flight,
                })
            })
            .collect();
        let Some(id) = choose_sink(&sinks, packet) else {
            break;
        };
        let (_, _, _, limit, stock) = targets.iter().copied().find(|t| t.0 == id).unwrap();
        assert!(quota.fits(id, item, limit, stock, packet));
        assert!(quota.reserve(id, item, limit, stock, packet));
        dispatched.push(id);
    }

    assert_eq!(dispatched, vec![1, 2, 2]);
    assert_eq!((quota.committed(1, item), quota.committed(2, item)), (4, 8));
    assert_eq!(maintain_request(8, 2, quota.committed(1, item)), 2);
    assert_eq!(sink_room(6, quota.committed(1, item)), 2);
    assert!(!quota.reserve(1, item, 8, 2, 0));
    assert!(!quota.release(1, item, 0) && !quota.release(1, item, 5));
    assert_eq!(quota.committed(1, item), 4);
    assert!(quota.release(1, item, 4));
    assert_eq!(quota.committed(1, item), 0);
}

#[test]
fn supply_plan_conserves_inventory_using_graph_route_costs() {
    let sink = c(5, 0);
    let mut g = MapGraph::default();
    g.chain(&[c(0, 0), c(1, 0), c(2, 0), c(3, 0), c(4, 0), sink], 10, 8);
    g.chain(&[c(5, 2), c(5, 1), sink], 15, 8);
    g.chain(&[c(6, 0), c(7, 0), sink], 15, 8);
    g.set(c(20, 20), 1, 8);

    let specs = [
        (3u32, c(0, 0), 20u32, 5u32),
        (1, c(5, 2), 18, 4),
        (2, c(6, 0), 15, 3),
        (4, c(20, 20), 99, 0),
    ];
    let sources: Vec<Source> = specs
        .iter()
        .filter_map(|&(id, cell, have, reserve)| {
            let cost = search(&g, cell, 4).time(sink)?;
            Some(Source {
                id,
                cost,
                have,
                reserve,
                committed: 0,
            })
        })
        .collect();
    let mut rev = sources.clone();
    rev.reverse();
    let first = plan_supply(25, &sources);
    assert_eq!(first, plan_supply(25, &rev));
    assert_eq!(first, vec![(1, 14), (2, 11)]);

    let mut updated = sources;
    for (id, n) in &first {
        updated.iter_mut().find(|s| s.id == *id).unwrap().committed += n;
    }
    let second = plan_supply(20, &updated);
    let free: u32 = updated.iter().map(|s| s.have - s.reserve).sum();
    let total: u32 = first.iter().chain(&second).map(|&(_, n)| n).sum();
    assert_eq!(second, vec![(2, 1), (3, 15)]);
    assert_eq!(total, free);
}

#[test]
fn far_64bit_coords_keep_deterministic_routes_and_block_invalidation() {
    let (bx, by): (Coord, Coord) = (-1_000_000_000_000, 2_000_000_000_000);
    let (start, mid_a, mid_b, goal) = (c(bx, by), c(bx, by + 1), c(bx + 1, by), c(bx + 1, by + 1));
    let other_block = c(bx - 64, by - 64);
    let mut g = MapGraph {
        local_min: Some(10),
        ..MapGraph::default()
    };
    g.chain(&[start, mid_a, goal], 10, 4);
    g.chain(&[start, mid_b, goal], 10, 4);
    g.set(other_block, 10, 4);

    let expected = Some(vec![start, mid_a, goal]);
    for reverse in [false, true] {
        g.reverse_neighbors = reverse;
        assert_eq!(route(&g, start, goal, 4), expected);
        assert_eq!(route_astar(&g, start, goal, 4, 10), expected);
        let near = nearest_accepting(&g, start, 4, &|v| v == mid_a || v == mid_b);
        assert_eq!(near, Some((mid_a, vec![start, mid_a])));
    }
    let mut cache = RouteCache::new(4);
    assert_eq!(cache.route(&g, start, goal, 4), expected);
    g.set(other_block, 99, 4);
    cache.invalidate(&[other_block]);
    assert_eq!(cache.route(&g, start, goal, 4), expected);
    assert_eq!(cache.hits(), 1);
    g.nodes.remove(&mid_a);
    cache.invalidate(&[mid_a]);
    let rerouted = Some(vec![start, mid_b, goal]);
    assert_eq!(cache.route(&g, start, goal, 4), rerouted);
    assert_eq!(cache.hits(), 1);
}

#[test]
fn directed_edge_invalidation_and_zero_service_blocking() {
    let (a, b, d) = (c(Coord::MAX - 2, 0), c(Coord::MAX - 1, 0), c(Coord::MAX, 0));
    let alt = c(Coord::MAX - 1, 1);
    let mut g = MapGraph::default();
    [a, b, d].into_iter().for_each(|v| g.set(v, 10, 4));
    g.set(alt, 0, 4);
    [(a, b), (b, d), (a, alt), (alt, d)]
        .into_iter()
        .for_each(|(u, v)| g.dir(u, v));

    let mut cache = RouteCache::new(4);
    assert_eq!(cache.route(&g, a, d, 4), Some(vec![a, b, d]));
    assert_eq!(cache.tree(&g, a, 0).time(d), Some(30));

    g.edges.get_mut(&a).unwrap().retain(|&n| n != b);
    cache.invalidate(&[a, b]);
    assert_eq!(cache.route(&g, a, d, 4), None);
    assert_eq!(cache.tree(&g, a, 4).path(d), None);

    g.set(alt, 25, 4);
    cache.invalidate(&[alt]);
    let rerouted = vec![a, alt, d];
    assert_eq!(
        nearest_accepting(&g, a, 4, &|v| v == d),
        Some((d, rerouted.clone()))
    );
    assert_eq!(cache.route(&g, a, d, 4), Some(rerouted));
}
