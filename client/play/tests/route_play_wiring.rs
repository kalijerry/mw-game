#![cfg(feature = "factory")]
//! `mw-play` 调度网与传输节点接线测试：请求桌/供货/维持/账本、传输节点/取回器/筛管/限量管、
//! 缺料/断链/越界/非法载荷拒收、游戏时间步长无关确定性、远坐标 64 位 `Coord` 确定性与存档往返。

mod node_fixture;
mod route_fixture;

use mw_content::logistics_blocks::register_logistics_blocks;
use mw_logistics::store::ItemStore as _;
use mw_logistics::Stack;
use mw_machine::register_machine_blocks;
use mw_mod_logistics::site::Failure;
use mw_play::{Conduits, Containers, Industry};
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};
use node_fixture::z;
use std::collections::BTreeSet;

const FAR_X: Coord = 1_000_000_000_000;
const FAR_Y: Coord = 1;
const FAR_Z: Coord = -900_000_000_000;

fn near(dx: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(dx, FAR_Y, dz)
}

fn far(dx: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, FAR_Y, FAR_Z + dz)
}

fn route_line(origin: fn(Coord, Coord) -> BlockPos, far_block: &str) -> route_fixture::Fx {
    let blocks = [
        (origin(0, 1), "base:chest"),
        (origin(1, 1), "base:route_node"),
        (origin(2, 1), "base:pipe_t0"),
        (origin(3, 1), "base:pipe_t0"),
        (origin(4, 1), "base:pipe_t0"),
        (origin(5, 1), far_block),
        (origin(6, 1), "base:chest"),
    ];
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_logistics_blocks(&mut reg).unwrap();
    let ind = Industry::new(&reg).unwrap();
    let cond = Conduits::new(&reg);
    let cont = Containers::new(&reg, 64);
    let mut world = World::new();
    let chunks: BTreeSet<_> = blocks.iter().map(|(p, _)| p.chunk()).collect();
    for cp in chunks {
        world.insert_chunk(cp, Chunk::filled(AIR));
    }
    world.drain_events();
    let mut fx = route_fixture::Fx {
        reg,
        world,
        ind,
        cond,
        cont,
    };
    for (pos, name) in blocks {
        fx.put(pos, name);
    }
    fx.settle();
    fx
}

fn stock(fx: &mut node_fixture::Fx, pos: BlockPos, item: u32, count: u32) {
    let chest = fx.cont.chest_at(&fx.world, pos).unwrap();
    assert_eq!(chest.write().unwrap().give(Stack { item, count }), count);
}

fn state(
    fx: &mut route_fixture::Fx,
    o: fn(Coord, Coord) -> BlockPos,
    item: u32,
) -> (u32, u32, u32) {
    (
        fx.count(o(0, 1), item),
        fx.count(o(6, 1), item),
        fx.ind.pipes().in_transit(),
    )
}

#[test]
fn desk_supply_order_catalog_and_ledger_are_wired() {
    let mut fx = route_line(near, "base:route_desk_block");
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    assert!(fx.ind.pipes().accepts_orders(near(5, 1)));
    assert!(!fx.ind.pipes().accepts_orders(near(1, 1)));
    fx.conf(near(1, 1), "route:add:supply:copper_dust:6");
    fx.give(near(0, 1), copper, 10);
    fx.give(near(0, 1), iron, 5);
    fx.run(1.5);
    assert_eq!(fx.ind.pipes().route_catalog(near(5, 1)), [(copper, 4)]);
    fx.conf(near(5, 1), "route:order:copper_dust:4");
    fx.run(10.0);
    assert_eq!(state(&mut fx, near, copper), (6, 4, 0));
    assert_eq!(fx.count(near(6, 1), iron), 0);
    let src = fx.ind.pipes().route_report(near(1, 1)).unwrap();
    let dst = fx.ind.pipes().route_report(near(5, 1)).unwrap();
    assert_eq!(
        (src.sent, src.received, dst.sent, dst.received),
        (4, 0, 0, 4)
    );
    assert!(dst.orders.is_empty());
    // 缺料请求：网络里无人供铁粉，账本记为 NoSupply。
    fx.conf(near(5, 1), "route:order:iron_dust:3");
    fx.run(3.0);
    let report = fx.ind.pipes().route_report(near(5, 1)).unwrap();
    assert_eq!(
        report.failures.first().map(|f| f.0),
        Some(Failure::NoSupply)
    );
    assert_eq!(report.orders, [(iron, 3)]);
    assert_eq!(fx.count(near(6, 1), iron), 0);
}

#[test]
fn transfer_node_retriever_filter_limiter_and_missing_chest_work() {
    let mut fx = node_fixture::build();
    let (copper, iron) = (fx.id("copper_dust"), fx.id("iron_dust"));
    let (list, _) = fx.ind.pipes().node_report(z(1, 1)).unwrap();
    assert_eq!(list, [z(2, 0), z(3, 0), z(5, 1)]);
    let limiter = fx.reg.lookup("base:pipe_limiter").unwrap();
    let filter = fx.reg.lookup("base:pipe_filter").unwrap();
    fx.world.set_block(z(3, 1), limiter);
    fx.settle();
    fx.ind.configure(z(3, 1), "limit:2").unwrap();
    fx.ind.configure(z(1, 1), "node:2").unwrap();
    fx.settle();
    fx.give(copper, 24);
    fx.run(30.0);
    let [d1, d2, d3] = fx.at_dests(copper);
    assert_eq!((d2, d3), (2, 2));
    assert_eq!(d1 + d2 + d3 + fx.count(z(0, 1), copper), 24);
    // 筛管只放行铜粉，铁粉不会到达下游 D2/D3。
    fx.world.set_block(z(3, 1), filter);
    fx.settle();
    fx.ind.set_pipe_filter(z(3, 1), &["copper_dust"]).unwrap();
    fx.settle();
    fx.give(iron, 4);
    fx.run(30.0);
    assert_eq!(fx.at_dests(iron), [4, 0, 0]);
    // 拆除源箱后传输节点失联，不再报告目的地。
    fx.world.set_block(z(0, 1), AIR);
    fx.settle();
    assert!(fx.ind.pipes().node_report(z(1, 1)).is_none());
    // 取回节点只补源箱已有的品种到 64 件。
    let mut rx = node_fixture::build();
    let retriever = rx.reg.lookup("base:transfer_retriever").unwrap();
    rx.world.set_block(z(1, 1), retriever);
    rx.settle();
    rx.give(copper, 1);
    stock(&mut rx, z(2, 0), copper, 40);
    stock(&mut rx, z(3, 0), copper, 60);
    stock(&mut rx, z(5, 1), iron, 10);
    rx.run(60.0);
    assert_eq!(rx.count(z(0, 1), copper), 64);
    assert_eq!(rx.at_dests(copper).iter().sum::<u32>(), 101 - 64);
    assert_eq!(rx.count(z(0, 1), iron), 0);
    assert_eq!(rx.ind.pipes().in_transit(), 0);
}

#[test]
fn broken_link_and_removed_route_node_handle_cargo_safely() {
    let mut fx = route_line(near, "base:route_node");
    let dust = fx.id("copper_dust");
    fx.conf(near(1, 1), "route:add:supply:*:0");
    fx.conf(near(5, 1), "route:add:maintain:copper_dust:12");
    fx.give(near(0, 1), dust, 20);
    fx.run(2.5);
    assert_eq!(fx.ind.pipes().in_transit(), 8);
    // 拆掉请求节点：模块掉落，在途货退回源箱。
    let module = fx.id("route_mod_maintain");
    fx.world.set_block(near(5, 1), AIR);
    let dropped: Vec<(u32, u32)> = fx.settle().into_iter().flat_map(|d| d.items).collect();
    assert_eq!(dropped, [(module, 1)]);
    fx.run(20.0);
    assert_eq!(state(&mut fx, near, dust), (20, 0, 0));
    // 断开中间管线：连通数归零，供货节点不再发出新货。
    let mut cut = route_line(near, "base:route_node");
    cut.conf(near(1, 1), "route:add:supply:*:0");
    cut.conf(near(5, 1), "route:add:maintain:copper_dust:8");
    cut.give(near(0, 1), dust, 8);
    cut.world.set_block(near(3, 1), AIR);
    cut.settle();
    cut.run(10.0);
    assert_eq!(
        cut.ind.pipes().route_report(near(5, 1)).unwrap().reachable,
        0
    );
    assert_eq!(state(&mut cut, near, dust), (8, 0, 0));
}

#[test]
fn invalid_payloads_and_out_of_bounds_configs_are_rejected() {
    let mut fx = route_line(near, "base:route_node");
    let dust = fx.id("copper_dust");
    fx.give(near(0, 1), dust, 12);
    let (node, pipe) = (near(5, 1), near(3, 1));
    let bad_node_specs = [
        "bogus:payload",
        "route:add:supply:no_such_item:0",
        "route:order:copper_dust:5",
        "route:order:copper_dust:0",
        "route:del:99",
        "route:kits:3",
        "route:add:extract:3:*",
        "node:4",
        "limit:5",
    ];
    for spec in bad_node_specs {
        assert!(!fx.ind.configurable(node, spec), "应拒收 {spec}");
        assert!(fx.ind.configure(node, spec).is_err(), "应拒收 {spec}");
    }
    for spec in ["route:add:desk", "limit:5", "node:1"] {
        assert!(!fx.ind.configurable(pipe, spec), "普通管应拒收 {spec}");
        assert!(fx.ind.configure(pipe, spec).is_err(), "普通管应拒收 {spec}");
    }
    // 默认槽位填满后再装模块必须拒收，且已有配置不变。
    fx.conf(node, "route:add:desk");
    let mut added = 1usize;
    while fx.ind.configurable(node, "route:add:sweep") {
        fx.conf(node, "route:add:sweep");
        added += 1;
    }
    assert!(added >= 1);
    assert!(fx.ind.configure(node, "route:add:sweep").is_err());
    assert_eq!(fx.ind.pipes().route_plugs(node).len(), added);
    assert_eq!(fx.count(near(0, 1), dust), 12);
    assert_eq!(fx.ind.pipes().in_transit(), 0);
}

#[test]
fn route_and_transfer_node_are_step_size_deterministic() {
    let run_route = |dt: f32| {
        let mut fx = route_line(near, "base:route_node");
        let dust = fx.id("copper_dust");
        fx.conf(near(1, 1), "route:add:supply:*:0");
        fx.conf(near(5, 1), "route:add:maintain:copper_dust:12");
        fx.give(near(0, 1), dust, 20);
        fx.run_step(4.5, dt);
        let src = fx.ind.pipes().route_report(near(1, 1)).unwrap();
        let dst = fx.ind.pipes().route_report(near(5, 1)).unwrap();
        (
            fx.count(near(0, 1), dust),
            fx.count(near(6, 1), dust),
            fx.ind.pipes().in_transit(),
            src.sent,
            dst.received,
        )
    };
    assert_eq!(run_route(0.1), run_route(0.25));
    assert_eq!(run_route(0.1), run_route(0.5));
    let (mut a, mut b) = (node_fixture::build(), node_fixture::build());
    let dust = a.id("copper_dust");
    a.give(dust, 40);
    b.give(dust, 40);
    for _ in 0..70 {
        a.ind.tick(0.1);
    }
    for _ in 0..14 {
        b.ind.tick(0.5);
    }
    assert_eq!(a.at_dests(dust), b.at_dests(dust));
    assert_eq!(a.ind.pipes().save_nodes(), b.ind.pipes().save_nodes());
}

#[test]
fn far_coord_64bit_route_matches_origin_and_survives_save() {
    let run_case = |origin: fn(Coord, Coord) -> BlockPos| {
        let mut fx = route_line(origin, "base:route_desk_block");
        let dust = fx.id("copper_dust");
        fx.conf(origin(1, 1), "route:add:supply:copper_dust:2");
        fx.give(origin(0, 1), dust, 14);
        fx.run(1.5);
        assert_eq!(fx.ind.pipes().route_catalog(origin(5, 1)), [(dust, 12)]);
        fx.conf(origin(5, 1), "route:order:copper_dust:12");
        fx.run(2.5);
        let mid = state(&mut fx, origin, dust);
        let mut store = MemoryStore::default();
        fx.ind.save_transit(&mut store).unwrap();
        let mut reloaded = route_line(origin, "base:route_desk_block");
        reloaded.ind.load_transit(&mut store).unwrap();
        reloaded.settle();
        assert_eq!(reloaded.ind.pipes().in_transit(), mid.2);
        fx.run(12.0);
        let end = state(&mut fx, origin, dust);
        (mid, end)
    };
    let (near_out, far_out) = (run_case(near), run_case(far));
    assert_eq!(far_out, near_out);
    assert_eq!(far_out.1, (2, 12, 0));
}
