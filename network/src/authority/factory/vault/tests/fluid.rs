//! 服务端的导入导出口：按游戏时间搬物品和液体，联机右键指定。
use super::*;

const IN: [Coord; 3] = [2, 2, 1];
const OUT: [Coord; 3] = [3, 2, 1];
const SOURCE: [Coord; 3] = [2, 3, 1];
const TARGET: [Coord; 3] = [3, 3, 1];
/// 两个口背后的箱子。
const FROM: [Coord; 3] = [2, 2, 2];
const INTO: [Coord; 3] = [3, 2, 2];
/// 口要挨着线缆才接得上网。
const TERMINAL: [Coord; 3] = [4, 1, 1];

#[test]
fn server_ports_move_cargo_and_take_commands() {
    let plan = plan();
    let packs = mw_packs::builtin();
    let mut reg = Registry::new();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    let (items, _) = pack_wire::build(&plan).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();

    let at = |p: [Coord; 3]| BlockPos::new(p[0], p[1], p[2]);
    let rack = [1, 1, 1];
    let blocks = [
        (rack, "base:vault_rack"),
        ([2, 1, 1], "base:vault_line_light"),
        (TERMINAL, "base:vault_term"),
        ([3, 1, 1], "base:vault_line_light"),
        (IN, "base:vault_port_in"),
        (OUT, "base:vault_port_out"),
        (SOURCE, "base:tank"),
        (TARGET, "base:tank"),
        (FROM, "base:chest"),
        (INTO, "base:chest"),
    ];
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(mw_world::AIR));
    let mut chunk = Chunk::filled(mw_world::AIR);
    for (p, name) in blocks {
        let block = reg.lookup(name).unwrap();
        world.set_block(at(p), block);
        chunk.set(at(p).local(), block);
    }
    let mut before = VaultNet::new(&reg);
    let events = world.drain_events();
    before.apply(&world, &events, &events);
    let disk = mw_vault_host::disk_for("vault_disk_fluid_1").unwrap();
    let stack = disk_stack(&items, &disk).unwrap();
    assert_eq!(
        before.use_rack(at(rack), Some(stack), &items),
        RackUse::Inserted
    );
    let disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
    let stack = disk_stack(&items, &disk).unwrap();
    assert_eq!(
        before.use_rack(at(rack), Some(stack), &items),
        RackUse::Inserted
    );
    assert!(before.save_state(&mut store, &items).is_empty());

    let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
        .unwrap()
        .expect("factory");
    let snap = crate::authority::terrain::TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: [(ChunkPos::new(0, 0, 0), chunk)].into(),
    };
    let revs = [([0, 0, 0], 1)].into();
    let mut now = 0;
    // 库网跟着带箱子的推进走。
    let mut chests =
        mw_mod_containers::Containers::new(Arc::new(pack_wire::build(&plan).unwrap().0));
    let plank = chests.items().id("plank").unwrap();
    let mut planks = vec![None; 27];
    planks[0] = Some(mw_items::ItemStack::new(plank, 8));
    chests.set_slots(FROM, planks);
    chests.set_slots(INTO, vec![None; 27]);
    let count = |chests: &mw_mod_containers::Containers, p| {
        let slots = chests.get(p).unwrap().slots();
        slots.iter().flatten().map(|s| s.count).sum::<u32>()
    };
    let mut step = |host: &mut FactoryHost, chests: &mut mw_mod_containers::Containers, beats| {
        for _ in 0..beats {
            now += 500;
            host.step_chests(&snap, &revs, now, chests).unwrap();
        }
    };
    step(&mut host, &mut chests, 1);
    // 任取一个工厂里登记过名字的液体。
    let fluid = (0..256).find(|&k| host.state.industry.fluid_key(k).is_some());
    let fluid = fluid.expect("登记过的液体");
    let tank = |host: &mut FactoryHost, p| host.state.tanks.tank_at(&host.mirror, at(p)).unwrap();
    let source = tank(&mut host, SOURCE);
    source.write().unwrap().fill(fluid, 2_000).unwrap();
    step(&mut host, &mut chests, 4);
    assert_eq!(source.read().unwrap().contents(), None);
    let view = host.vault_view(TERMINAL, None).expect("terminal online");
    assert!(view.lines.iter().any(|l| l.fluid && l.count == 2_000));

    assert_eq!(count(&chests, FROM), 0);
    assert!(view.lines.iter().any(|l| !l.fluid && l.count == 8));
    let port = |host: &mut FactoryHost| match host.vault_view(OUT, None).expect("port").page {
        Some(RemotePage::Port { fluid, items, .. }) => (fluid, items.concat()),
        other => panic!("{other:?}"),
    };
    assert_eq!(port(&mut host), Default::default());
    let idle = tank(&mut host, TARGET);
    step(&mut host, &mut chests, 4);
    assert_eq!(idle.read().unwrap().contents(), None, "没指定就不送");
    let next = VaultOp::Gear(GearOp::PortFluid);
    assert_eq!(VaultOp::decode(&next.encode()).unwrap(), next);
    assert!(host.vault_apply(OUT, &next));
    let shown = port(&mut host);
    assert!(!shown.0.is_empty());
    let view = host.vault_view(OUT, None).unwrap();
    assert_eq!(TerminalView::decode(&view.encode()), Ok(view));
    let target = tank(&mut host, TARGET);
    step(&mut host, &mut chests, 4);
    assert_eq!(target.read().unwrap().contents(), Some((fluid, 2_000)));
    // 网络里没有液体了，再换一次就是不送。
    assert!(host.vault_apply(OUT, &next));
    assert!(port(&mut host).0.is_empty());
    // 拿着木板点导出口：指定它，下一拍往箱子里送。
    let pick = VaultOp::Gear(GearOp::PortItem {
        item: "plank".into(),
    });
    assert_eq!(VaultOp::decode(&pick.encode()).unwrap(), pick);
    assert!(host.vault_apply(OUT, &pick));
    assert_eq!(port(&mut host).1, "plank");
    step(&mut host, &mut chests, 4);
    assert_eq!(count(&chests, INTO), 8);
}

#[test]
fn taking_fluid_into_empty_buckets_over_the_wire_conserves_quantities() {
    let (_dir, mut st) = server();
    let items = st.players.registry().fresh();
    let mut fluid_disk = mw_vault_host::disk_for("vault_disk_fluid_1").unwrap();
    let water = st
        .factory
        .as_ref()
        .unwrap()
        .state
        .industry
        .shop
        .fluid_id("water")
        .expect("water fluid id");
    fluid_disk.insert(water, 2_500);
    let carried = Carried::of(&items, disk_stack(&items, &fluid_disk).unwrap());
    let insert = VaultOp::Gear(GearOp::RackInsert {
        slot: 0,
        bay: 1,
        disk: carried,
    });
    let stage = st.players.plan_give(ME, "bucket", 3).unwrap();
    st.players.commit_stage(stage, 0);
    let host = st.factory.as_mut().unwrap();
    assert!(host.vault_apply([1, 1, 1], &insert));
    let water_ml = |st: &mut AuthorityState| {
        let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
        let prefix = format!("{water}:");
        view.lines
            .iter()
            .find(|l| l.fluid && l.key.starts_with(&prefix))
            .map_or(0, |l| l.count)
    };
    let take_fluid = |fluid: &str, buckets| VaultOp::TakeFluid {
        slot: 0,
        fluid: fluid.into(),
        buckets,
    };
    let op = take_fluid("water", 2);
    assert_eq!(VaultOp::decode(&op.encode()).unwrap(), op);
    assert!(
        send(&mut st, 1, take_fluid("steam", 1)).is_err(),
        "无对应桶"
    );
    assert!(
        send(&mut st, 2, take_fluid("water", 3)).is_err(),
        "液体不够"
    );
    assert_eq!((water_ml(&mut st), bag(&st, "bucket")), (2_500, 3));
    send(&mut st, 3, op).unwrap();
    assert_eq!(
        (
            water_ml(&mut st),
            bag(&st, "bucket"),
            bag(&st, "bucket_water")
        ),
        (500, 1, 2),
        "单笔取液数量守恒"
    );
    // 重放：日志里的同一笔 TakeFluid 在恢复时只扣一次，不足一桶时跳过。
    let replay_op = take_fluid("water", 1);
    let part = st.vault_part(TERM, &replay_op).unwrap();
    let before_rev = current_rev(&mut st, &part.name).unwrap();
    redo(&mut st, &part.name, &part.stage, part.post).unwrap();
    assert_eq!(water_ml(&mut st), 500);
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), before_rev + 1);
    // 再补充 1000 mL 后重放一次：恰好扣 1000 mL。
    let host = st.factory.as_mut().unwrap();
    let mut extra = mw_vault_host::disk_for("vault_disk_fluid_1").unwrap();
    extra.insert(water, 1_000);
    host.vault
        .as_mut()
        .unwrap()
        .net
        .racks()
        .insert(BlockPos::new(1, 1, 1), 2, extra)
        .unwrap();
    let part2 = st.vault_part(TERM, &replay_op).unwrap();
    redo(&mut st, &part2.name, &part2.stage, part2.post).unwrap();
    assert_eq!(water_ml(&mut st), 500);
}

#[test]
fn a_full_bag_with_one_empty_bucket_swaps_it_in_place() {
    let (_dir, mut st) = server();
    let items = st.players.registry().fresh();
    let water = &st.factory.as_ref().unwrap().state.industry.shop;
    let water = water.fluid_id("water").expect("water fluid id");
    let mut disk = mw_vault_host::disk_for("vault_disk_fluid_1").unwrap();
    disk.insert(water, 1_000);
    let insert = VaultOp::Gear(GearOp::RackInsert {
        slot: 0,
        bay: 1,
        disk: Carried::of(&items, disk_stack(&items, &disk).unwrap()),
    });
    let host = st.factory.as_mut().unwrap();
    assert!(host.vault_apply([1, 1, 1], &insert));
    let slots = st.players.core(ME).unwrap().survival.inv.len();
    for (item, count) in [("bucket", 1), ("plank", 64 * (slots as u32 - 1))] {
        let stage = st.players.plan_give(ME, item, count).unwrap();
        st.players.commit_stage(stage, 0);
    }
    assert!(st.players.plan_give(ME, "dirt", 1).is_err(), "背包已满");
    let take = VaultOp::TakeFluid {
        slot: 0,
        fluid: "water".into(),
        buckets: 1,
    };
    send(&mut st, 1, take).unwrap();
    assert_eq!((bag(&st, "bucket"), bag(&st, "bucket_water")), (0, 1));
}
