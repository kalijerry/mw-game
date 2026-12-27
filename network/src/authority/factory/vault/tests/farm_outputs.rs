//! 导入口与箱子共用节拍、容量和权限，不挪用其他站点的库存。
use super::*;
use mw_items::ItemStack;
use mw_mod_containers::{Access, Containers};

const TRAP: BlockPos = BlockPos::new(2, 2, 3);
const CHEST: [Coord; 3] = [2, 3, 2];
const RACK: BlockPos = BlockPos::new(1, 1, 2);

#[test]
fn import_from_chest_and_trap_shares_one_budget_and_keeps_unaccepted_fish() {
    let plan = PackPlan {
        ordered: mw_packs::builtin().manifests(),
    };
    let mut reg = Registry::new();
    let packs = mw_packs::builtin();
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut reg).unwrap();
    }
    let mut chunk = Chunk::filled(mw_world::AIR);
    for (p, name) in [
        (RACK, "base:vault_rack"),
        (BlockPos::new(2, 1, 2), "base:vault_line_light"),
        (BlockPos::new(3, 1, 2), "base:vault_term"),
        (BlockPos::new(2, 2, 2), "base:vault_port_in"),
        (BlockPos::new(2, 3, 2), "base:chest"),
        (TRAP, "base:fish_trap"),
        (TRAP.offset([1, 0, 0]), "base:water"),
    ] {
        let block = reg
            .lookup(name)
            .unwrap_or_else(|| reg.register(mw_world::BlockDef::solid(name, 0)).unwrap());
        chunk.set(p.local(), block);
    }
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let mut host = FactoryHost::for_plan(&plan, &reg, (1, 0), &mut store)
        .unwrap()
        .unwrap();
    let snap = crate::authority::terrain::TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: [(ChunkPos::new(0, 0, 0), chunk)].into(),
    };
    let revs = [([0, 0, 0], 1)].into();
    host.step(&snap, &revs, 0).unwrap();
    host.step(&snap, &revs, 2_400_000).unwrap();
    let mut chests = Containers::new(Arc::new(pack_wire::build(&plan).unwrap().0));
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
