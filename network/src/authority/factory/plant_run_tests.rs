//! 同一座厂分别交给联机服务端和单机用的工厂状态：照一键图纸搭好、喂同样的料，
//! 每隔一段看一次，厂里的现状和出口里的货逐项相同。

use super::domain_tests::{registry_of, whole_plan};
use super::FactoryHost;
use crate::authority::{chests::ChestHost, pack_wire, terrain::TerrainSnapshot};
use mw_factory_host::{FactoryState, HallView, HALL_PRINTS};
use mw_mod_logistics::site::Containers;
use mw_save::DirStore;
use mw_world::{
    coord, BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 终端，四周留得下整张图纸。
const AT: BlockPos = BlockPos::new(0, 80, 0);
/// 一刻的毫秒数。
const TICK: u64 = 50;

/// 搭好的场地，和图纸上的进出口。
pub(super) struct Site {
    pub(super) world: World,
    pub(super) ins: Vec<BlockPos>,
    pub(super) fills: Vec<BlockPos>,
    pub(super) outs: Vec<BlockPos>,
}

/// 照图纸 `id` 搭一座厂，终端在 `terminal`。
pub(super) fn raise(id: &str, reg: &Registry, terminal: BlockPos) -> Site {
    let print = HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    let mut world = World::new();
    let home = terminal.chunk();
    let far = print.last.into_iter().max().unwrap() / 16 + 1;
    for (x, z) in (-far..=far).flat_map(|x| (-far..=far).map(move |z| (x, z))) {
        for y in 4..9 {
            let empty = Chunk::filled(AIR);
            world.insert_chunk(
                ChunkPos::new(home.x + coord(x), y, home.z + coord(z)),
                empty,
            );
        }
    }
    let block = |name: &str| reg.lookup(&format!("base:{name}")).unwrap();
    world.set_block(terminal, block(print.terminal_block));
    let plan = print.plan(reg, terminal, 0, |p| world.block(p)).unwrap();
    for (at, id) in plan.gaps().collect::<Vec<_>>() {
        world.set_block(at, id);
    }
    let mut site = Site {
        world,
        ins: Vec::new(),
        fills: Vec::new(),
        outs: Vec::new(),
    };
    for (cell, name) in print.layout() {
        let at = terminal.offset([0, 1, 2].map(|i| cell[i] - print.terminal[i]));
        if name.starts_with("port_energy_") {
            // 这几张图纸的能量口都在东墙。
            let cable = block(&name.replace("port_energy", "cable"));
            site.world.set_block(at.offset([1, 0, 0]), cable);
            site.world
                .set_block(at.offset([2, 0, 0]), block("creative_source"));
        }
        match name {
            "port_item_in" => site.ins.push(at),
            "port_item_out" => site.outs.push(at),
            _ if name.starts_with("port_fluid_in") => site.fills.push(at),
            _ => {}
        }
    }
    let events = site.world.drain_events();
    mw_world::body::mend(&mut site.world, reg, &events);
    site
}

/// 往各口里放料，一个口一样；固体按件，流体按毫升。
fn feed(state: &mut FactoryState, site: &Site, goods: &[(&str, u32)], fluids: &[(&str, u32)]) {
    for (&at, &(key, n)) in site.ins.iter().zip(goods) {
        let id = state.industry.items().id(key).unwrap().0;
        let taken = state
            .industry
            .with_machine(at, |port| port.input.insert(id, n));
        assert_eq!(taken, Some(n), "{key}");
    }
    for (&at, &(key, ml)) in site.fills.iter().zip(fluids) {
        let id = state.industry.shop.fluid_id(key).unwrap();
        let taken = state
            .industry
            .with_machine(at, |port| port.tanks_in[0].write().unwrap().fill(id, ml));
        assert_eq!(taken, Some(Ok(ml)), "{key}");
    }
}

/// 厂房现状和每个出料口里的货。
fn seen(state: &FactoryState, site: &Site) -> (HallView, Vec<Vec<(u32, u32)>>) {
    let read = |&at| state.industry.read_machine(at, |port| port.output.items());
    let outs = site.outs.iter().map(read);
    (
        state.plant_view(AT).unwrap(),
        outs.map(Option::unwrap).collect(),
    )
}

/// 两边各跑 `warm_ms` 等厂房就绪，再喂料跑 `ms`；最后得做出 `made`。
fn same(
    id: &str,
    goods: &[(&str, u32)],
    fluids: &[(&str, u32)],
    made: (&str, u32),
    warm_ms: u64,
    ms: u64,
) {
    let plan = whole_plan();
    let reg = registry_of(&plan);
    let site = raise(id, &reg, AT);

    let wire = pack_wire::build(&plan).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store);
    let mut host = host.unwrap().unwrap();
    let mut chests = ChestHost::new(Arc::new(wire.0));
    let chunks: BTreeMap<_, _> = site
        .world
        .shared_chunks()
        .map(|(p, c)| (p, (*c).clone()))
        .collect();
    let revs = chunks.keys().map(|p| ([p.x, p.y, p.z], 1)).collect();
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 1,
        chunks,
    };

    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let (mut alone, start) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    assert_eq!(start, 0);
    let mut boxes = Containers::new(&reg, 64);
    let mut world = World::new();
    for (pos, chunk) in &snap.chunks {
        world.insert_chunk(*pos, chunk.clone());
    }
    let loaded = world.drain_events();
    alone.on_events(&world, &loaded, &mut boxes);

    let mut now = 0;
    let mut run = |host: &mut FactoryHost, alone: &mut FactoryState, ms: u64| {
        for _ in 0..ms / TICK {
            now += TICK;
            host.step_chests(&snap, &revs, now, &mut chests.containers)
                .unwrap();
            // 单机每帧都报一次世界变化，没有变化也报。
            alone.on_events(&world, &[], &mut boxes);
            alone.advance(TICK).unwrap();
        }
        let server = seen(&host.state, &site);
        assert_eq!(server, seen(alone, &site), "{id} 到 {now} 毫秒时两边不同");
        server
    };
    let (view, _) = run(&mut host, &mut alone, warm_ms);
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    for state in [&mut host.state, &mut alone] {
        feed(state, &site, goods, fluids);
    }
    let mut last = Vec::new();
    for _ in 0..10 {
        last = run(&mut host, &mut alone, ms / 10).1;
    }
    let item = alone.industry.items().id(made.0).unwrap().0;
    let total = last.iter().flatten().filter(|o| o.0 == item).map(|o| o.1);
    assert_eq!(total.sum::<u32>(), made.1, "{id}");
    // 运出厂的件数记在终端名下，任务书的整厂出货条件读它。
    let shipped = host.state.plant_shipments();
    let (at, _, goods) = shipped.first().unwrap();
    let out = |(k, n): &(String, u64)| k.ends_with(made.0) && *n >= u64::from(made.1);
    assert!(*at == AT && goods.iter().any(out), "{id} {shipped:?}");
}

/// 要洁净的厂：8 枚裸片封成 8 枚芯片。
#[test]
fn the_server_packages_chips_exactly_like_a_lone_world() {
    let goods = [
        ("chip_g2", 8),
        ("copper_plate", 1),
        ("wire", 2),
        ("sand", 1),
    ];
    let fluids = [("molten_tin", 40), ("naphtha", 100)];
    same("pack_shop", &goods, &fluids, ("ic_g2", 8), 120_000, 90_000);
}

/// 固体、液体来回变的厂：8 煤、12 矿炼成 16 块钢板。
#[test]
fn the_server_makes_steel_exactly_like_a_lone_world() {
    let goods = [("coal", 8), ("iron_ore", 12)];
    let fluids = [("oxygen", 600), ("water", 1_200)];
    same(
        "steel_hall",
        &goods,
        &fluids,
        ("plate_steel", 16),
        5_000,
        120_000,
    );
}

/// 只投煤时焦炉的副产照样出厂，任务书要的钢锭和钢板一件都不记。
#[test]
fn byproducts_do_not_count_as_the_main_product() {
    let plan = whole_plan();
    let reg = registry_of(&plan);
    let site = raise("steel_hall", &reg, AT);
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut boxes = Containers::new(&reg, 64);
    let mut world = World::new();
    for (pos, chunk) in site.world.shared_chunks() {
        world.insert_chunk(pos, (*chunk).clone());
    }
    let loaded = world.drain_events();
    state.on_events(&world, &loaded, &mut boxes);
    let mut run = |state: &mut FactoryState, ms: u64| {
        for _ in 0..ms / TICK {
            state.on_events(&world, &[], &mut boxes);
            state.advance(TICK).unwrap();
        }
    };
    run(&mut state, 5_000);
    feed(&mut state, &site, &[("coal", 8)], &[]);
    run(&mut state, 60_000);
    let shipped = state.plant_shipments();
    let goods = &shipped[0].2;
    assert!(goods.iter().any(|(_, n)| *n > 0), "{goods:?}");
    assert!(!goods.iter().any(|(k, _)| k.contains("steel")), "{goods:?}");
}
