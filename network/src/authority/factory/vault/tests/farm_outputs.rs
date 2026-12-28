//! 导入口与箱子共用节拍、容量和权限，不挪用其他站点的库存。
use super::*;
use crate::authority::chests::ChestHost;
use crate::authority::handoff::HandoffLog;
use crate::authority::handoff_replay::recover;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot};
use mw_items::ItemStack;
use mw_mod_containers::{Access, Containers};

const TRAP: BlockPos = BlockPos::new(2, 2, 3);
const CHEST: [Coord; 3] = [2, 3, 2];
const RACK: BlockPos = BlockPos::new(1, 1, 2);

const HOP: [Coord; 3] = [2, 1, 3];

fn setup(placed: u64) -> (tempfile::TempDir, AuthorityState, TerrainSnapshot) {
    let plan = PackPlan {
        ordered: mw_packs::builtin().manifests(),
    };
    let reg = crate::authority::block_definitions().unwrap();
    let mut chunk = Chunk::filled(mw_world::AIR);
    for (p, name) in [
        (RACK, "base:vault_rack"),
        (BlockPos::new(2, 1, 2), "base:vault_line_light"),
        (BlockPos::new(3, 1, 2), "base:vault_term"),
        (BlockPos::new(2, 2, 2), "base:vault_port_in"),
        (BlockPos::new(2, 3, 2), "base:chest"),
        (TRAP, "base:fish_trap"),
        (TRAP.offset([0, -1, 0]), "base:hopper_floor"),
        (TRAP.offset([1, 0, 0]), "base:water"),
    ] {
        let block = reg.lookup(name).expect(name);
        chunk.set(p.local(), block);
    }
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan, reg, (1, placed), &mut store)
        .unwrap()
        .unwrap();
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: [(ChunkPos::new(0, 0, 0), chunk)].into(),
    };
    let revs = [([0, 0, 0], 1)].into();
    host.step(&snap, &revs, placed).unwrap();
    let names = Arc::new(NameTable::from_registry(reg));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), snap.chunks.clone()));
    let world = set.build(WorldConfig::default()).unwrap();
    let items = Arc::new(pack_wire::build(&plan).unwrap().0);
    let mut st = AuthorityState::for_test(
        world,
        names,
        Arc::new(NameTable::from_names(vec![])),
        Default::default(),
        Default::default(),
    );
    st.chunk_revs = revs;
    st.chests = ChestHost::new(items);
    st.chests.containers.set_slots(HOP, vec![None; 5]);
    st.factory = Some(host);
    (dir, st, snap)
}

#[test]
fn import_from_chest_and_trap_shares_one_budget_and_keeps_unaccepted_fish() {
    let (_dir, mut st, snap) = setup(0);
    let mut host = st.factory.take().unwrap();
    host.step(&snap, &st.chunk_revs, 2_400_000).unwrap();
    let mut chests = Containers::new(Arc::new(st.chests.items().fresh()));
    let count = |host: &FactoryHost| {
        host.state
            .site_tray(TRAP)
            .iter()
            .map(|(_, n)| *n)
            .sum::<u32>()
    };
    assert_eq!(count(&host), 4);
    // 没有盘时一件也不扣。
    assert!(!host.tick_vault_ports(500, &mut chests));
    assert_eq!(count(&host), 4);
    let vault = host.vault.as_mut().unwrap();
    let disk = mw_vault_host::disk_for("vault_disk_1").unwrap();
    let stack = disk_stack(&vault.items, &disk).unwrap();
    assert_eq!(
        vault.net.use_rack(RACK, Some(stack), &vault.items),
        RackUse::Inserted
    );
    let mut access = Access::placed(11);
    assert!(access.install(11, true));
    chests.locks.set([2, 2, 3], Some(Arc::new(access)));
    assert!(!host.tick_vault_ports(500, &mut chests));
    assert_eq!(count(&host), 4);
    chests.locks.set([2, 2, 3], None);
    let plank = chests.items().id("plank").unwrap();
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(plank, 3));
    chests.set_slots(CHEST, slots);
    assert!(!host.tick_vault_ports(499, &mut chests));
    assert!(host.tick_vault_ports(1, &mut chests));
    assert_eq!(count(&host), 3);
    assert!(chests
        .get(CHEST)
        .unwrap()
        .slots()
        .iter()
        .all(Option::is_none));
    assert!(host.tick_vault_ports(500, &mut chests));
    assert_eq!(count(&host), 0);
    assert!(!host.tick_vault_ports(500, &mut chests));
    let view = host.vault_view([3, 1, 2], None).unwrap();
    assert!(view
        .lines
        .iter()
        .any(|l| l.key == "fish_raw" && l.count == 4));
    assert!(view.lines.iter().any(|l| l.key == "plank" && l.count == 3));
}

fn before_first_fish() -> (tempfile::TempDir, AuthorityState) {
    let (dir, mut st, snap) = setup(100);
    let revs = st.chunk_revs.clone();
    let host = st.factory.as_mut().unwrap();
    let v = host.vault.as_mut().unwrap();
    v.net
        .racks()
        .insert(RACK, 0, mw_vault_host::disk_for("vault_disk_1").unwrap())
        .unwrap();
    // 599500 ms 存档。鱼篓还差 600 ms 出货，导入口下一拍还差 500 ms。
    host.step(&snap, &revs, 599_500).unwrap();
    st.world.advance(599_500).unwrap();
    st.step_hoppers().unwrap();
    (dir, st)
}

fn check_hopper(st: &mut AuthorityState) {
    let fish = st.chests.items().id("fish_raw").unwrap();
    let slots = st.chests.containers.get(HOP).unwrap().slots();
    assert_eq!(slots[0], Some(ItemStack::new(fish, 1)));
    let host = st.factory.as_mut().unwrap();
    assert!(host.state.site_tray(TRAP).is_empty());
    assert!(host.vault_view([3, 1, 2], None).unwrap().lines.is_empty());
}

#[test]
fn replay_does_not_let_an_earlier_import_beat_steal_the_hopper_take() {
    let (dir, mut live) = before_first_fish();
    live.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    // 两次心跳之间只记录一次漏斗搬运，恢复时须一次推进这 900 ms。
    for _ in 0..9 {
        live.world.advance(100).unwrap();
        live.step_factory_slice().unwrap();
        live.step_hoppers().unwrap();
    }
    check_hopper(&mut live);
    let (_other, mut after) = before_first_fish();
    after.storage.handoff = live.storage.handoff.take();
    assert_eq!(recover(&mut after, 0).unwrap().redone, 1);
    check_hopper(&mut after);
}

#[test]
fn heartbeats_cover_more_than_one_import_window_without_an_applied_record() {
    let prepare = || {
        let (dir, mut st) = before_first_fish();
        let plank = st.chests.items().id("plank").unwrap();
        let mut slots = vec![None; 27];
        slots[..4].fill(Some(ItemStack::new(plank, 64)));
        st.chests.containers.set_slots(CHEST, slots);
        (dir, st)
    };
    let verify = |st: &mut AuthorityState| {
        let plank = st.chests.items().id("plank").unwrap();
        // 25 秒共 50 拍，每拍先向正上方箱子取 4 件，侧面的鱼仍在盘里。
        assert_eq!(
            st.chests.containers.get(CHEST).unwrap().count_of(plank.0),
            56
        );
        let host = st.factory.as_mut().unwrap();
        let view = host.vault_view([3, 1, 2], None).unwrap();
        assert!(view
            .lines
            .iter()
            .any(|l| l.key == "plank" && l.count == 200));
        assert_eq!(host.state.site_tray(TRAP), vec![("fish_raw".into(), 1)]);
    };
    let (dir, mut live) = prepare();
    live.storage.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    for _ in 0..25 {
        live.world.advance(1_000).unwrap();
        live.step_factory_slice().unwrap();
        live.beat_journal().unwrap();
    }
    verify(&mut live);
    let (_dir, mut after) = prepare();
    after.storage.handoff = live.storage.handoff.take();
    let replay = recover(&mut after, 0).unwrap();
    assert_eq!((replay.redone, replay.factory_ms), (0, 624_500));
    verify(&mut after);
}
