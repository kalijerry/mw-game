//! 同一出货盘由漏斗和库网争用。比较分步、快进和库网保存读回的拍点。
use mw_factory_host::{FactoryState, SiteBinding};
use mw_items::ItemStack;
use mw_mod_containers::hopper::HopperWorld;
use mw_runtime::PackPlan;
use mw_vault_host::{disk_for, VaultNet};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, World, AIR};

const TRAP: BlockPos = BlockPos::new(2, 2, 3);
const RACK: BlockPos = BlockPos::new(1, 1, 2);

struct Outlet;
impl HopperWorld for Outlet {
    fn block_name(&self, p: [Coord; 3]) -> Option<&str> {
        match p {
            [2, 2, 2] => Some("base:vault_port_in"),
            [2, 2, 3] => Some("base:fish_trap"),
            _ => None,
        }
    }
    fn slots(&mut self, _: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        None
    }
    fn set_slots(&mut self, _: [Coord; 3], _: Vec<Option<ItemStack>>) {
        unreachable!()
    }
    fn allows(&self, _: [Coord; 3], _: [Coord; 3]) -> bool {
        true
    }
}

fn run(steps: &[u64], reopen: bool) -> bool {
    let reg = mw_network::authority::block_definitions().unwrap();
    let packs = mw_packs::builtin();
    let plan = PackPlan {
        ordered: packs.manifests(),
    };
    let (items, recipes) = packs
        .build_catalog(
            Some(&plan),
            &[],
            |c| {
                mw_sandbox::append_items(c)?;
                packs.append_items(&plan, c)?;
                Ok(())
            },
            mw_sandbox::append_tool_tail,
        )
        .unwrap();
    let (mut state, _) = FactoryState::open(reg, items.fresh(), &recipes, 1, None).unwrap();
    let bindings = [SiteBinding {
        block: "base:fish_trap",
        target: mw_packs::FARM_DEVICES_ID,
        place_args: "trap",
    }];
    let sites = mw_packs::pack_sites();
    state.install_sites(&sites.modules, &bindings, reg).unwrap();
    let host = state.sites.as_mut().unwrap();
    host.set_world_sites(sites.world_sites);
    host.watch_world::<mw_packs::FarmDeviceView>(
        mw_packs::FARM_DEVICES_ID,
        &mw_packs::DEVICE_PROBES,
        reg,
    );
    host.watch_port_stock::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for (pos, key) in [
        (RACK, "base:vault_rack"),
        (BlockPos::new(2, 1, 2), "base:vault_line_light"),
        (BlockPos::new(2, 2, 2), "base:vault_port_in"),
        (TRAP, "base:fish_trap"),
        (TRAP.offset([1, 0, 0]), "base:water"),
    ] {
        world.set_block(pos, reg.lookup(key).expect(key));
    }
    let events = world.drain_events();
    let mut net = VaultNet::new(reg);
    net.apply(&world, &events, &events);
    net.racks()
        .insert(RACK, 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    let mut chests = mw_mod_logistics::site::Containers::new(reg, 64);
    // 鱼篓在 100 ms 放下，到 600100 ms 才有第一条鱼。
    state.advance(100).unwrap();
    state.on_events_with_chests(&world, &events, &events, &mut chests);
    let start = if reopen { 599_900 } else { 599_500 };
    state.advance(start - 100).unwrap();
    assert!(!net.tick_ports(&mut Outlet, &items, start, Some((&mut state, &world))));
    if reopen {
        let dir = tempfile::tempdir().unwrap();
        let mut store = mw_save::DirStore::create(dir.path(), reg, Default::default()).unwrap();
        assert!(net.save_state(&mut store, &items).is_empty());
        net = VaultNet::new(reg);
        assert!(net.load_state(&mut store, &items).is_empty());
        net.apply(&world, &events, &events);
    }
    let mut moved = false;
    for &elapsed in steps {
        let mut left = elapsed;
        while left > 0 {
            let (dt, port_dt) = net.port_step(left);
            state.advance(dt).unwrap();
            moved |= net.tick_ports(&mut Outlet, &items, port_dt, Some((&mut state, &world)));
            left -= dt;
        }
    }
    assert_eq!(state.port_tray(&world, TRAP).is_empty(), moved);
    moved
}

#[test]
fn a_port_must_not_take_an_output_created_after_its_beat() {
    assert!(!run(&[100; 9], false));
    assert!(
        !run(&[900], false),
        "600000 ms 这一拍取不了 600100 ms 的鱼，600400 ms 应留给漏斗"
    );
}

#[test]
fn a_reopened_port_keeps_its_partial_beat() {
    assert!(
        !run(&[100; 5], true),
        "存档时过了 400 ms，下一拍应在 100 ms 后"
    );
}

#[test]
fn long_gaps_keep_only_twenty_beats_and_the_actual_remainder() {
    let reg = mw_network::authority::block_definitions().unwrap();
    let items = mw_sandbox::builtin().unwrap().0;
    let mut net = VaultNet::new(reg);
    assert_eq!(net.port_step(u64::MAX), (u64::MAX, u64::MAX));
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.set_block(
        BlockPos::new(2, 2, 2),
        reg.lookup("base:vault_port_in").unwrap(),
    );
    let events = world.drain_events();
    net.apply(&world, &events, &events);
    net.tick_ports(&mut Outlet, &items, 400, None);
    let mut left = u64::MAX;
    let mut intervals = Vec::new();
    while left > 0 {
        let (dt, port_dt) = net.port_step(left);
        assert!(dt > 0 && dt <= left && intervals.len() < 21);
        net.tick_ports(&mut Outlet, &items, port_dt, None);
        intervals.push(port_dt);
        left -= dt;
    }
    // 初始还差 100 ms，首拍之后最多再走 19 拍，最后剩 15 ms。
    assert_eq!(intervals[0], 100);
    assert_eq!(intervals[1..20], [500; 19]);
    assert_eq!(intervals[20..], [15]);
    assert_eq!(net.port_step(500), (485, 485));
}

#[test]
fn ports_read_old_filters_and_reject_invalid_clock_values() {
    use mw_save::{StateStore, Writer};
    let reg = mw_network::authority::block_definitions().unwrap();
    let items = mw_sandbox::builtin().unwrap().0;
    let mut net = VaultNet::new(reg);
    let dir = tempfile::tempdir().unwrap();
    let mut store = mw_save::DirStore::create(dir.path(), reg, Default::default()).unwrap();
    let mut old = Writer::new();
    old.u8(2)
        .u32(1)
        .pos(RACK)
        .str("stone")
        .u32(1)
        .pos(TRAP)
        .u32(7);
    store.write_state("vault-ports", &old.finish()).unwrap();
    assert!(net.load_state(&mut store, &items).is_empty());
    assert_eq!(net.port_item(RACK), Some(items.id("stone").unwrap()));
    assert_eq!(net.port_fluid(TRAP), Some(7));
    let mut invalid = Writer::new();
    invalid.u8(3).u32(0).u32(0).u64(500);
    store.write_state("vault-ports", &invalid.finish()).unwrap();
    assert!(net
        .load_state(&mut store, &items)
        .iter()
        .any(|e| e.contains("余时越界")));
}
