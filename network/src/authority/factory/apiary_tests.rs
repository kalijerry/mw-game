//! 联机的蜂箱站点与世界相接的读数。
use super::{pack_wire, FactoryHost};
/// 联机的蜂箱同样看得见周围：近旁的堆肥箱和宿主报来的气候进场地。
#[cfg(feature = "husbandry")]
#[test]
fn a_hosted_apiary_reads_its_surroundings() {
    let mut reg = registry();
    let mut block = |name: &'static str| {
        reg.lookup(name)
            .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap())
    };
    let (wood, composter) = (block("base:apiary_wood"), block("base:composter"));
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), wood);
    chunk.set(TERMINAL.offset([1, 0, 0]).local(), composter);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.report_climate(std::sync::Arc::new(|_| (0, 2)));
    for tick in 0..4 {
        host.step(&snap, &revs, tick * 50).unwrap();
    }
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    let views = sites
        .snapshot::<mw_runtime::sites::SiteViews<mw_packs::ApiaryView>>()
        .expect("蜂箱视图");
    let view = views.values().next().expect("应有蜂箱");
    assert_eq!(view.near, ["base:composter".to_owned()]);
    assert_eq!(view.climate, (0, 2));
}

/// 贴着实验室终端放下的部件会被认出来。
#[cfg(feature = "culture")]
#[test]
fn a_hosted_lab_sees_the_part_against_it() {
    let mut reg = registry();
    let mut block = |name: &'static str| {
        reg.lookup(name)
            .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap())
    };
    let terminal = block(mw_packs::LAB_TERMINAL_BLOCK);
    let chamber = block("base:mutagen_chamber_t4");
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), terminal);
    chunk.set(TERMINAL.offset([0, 0, 1]).local(), chamber);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    for tick in 0..4 {
        host.step(&snap, &revs, tick * 50).unwrap();
    }
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    let views = sites
        .snapshot::<mw_runtime::sites::SiteViews<mw_packs::CultureView>>()
        .expect("实验室视图");
    let view = views.values().next().expect("应有实验室终端");
    assert_eq!(view.parts, [mw_packs::LabPart::Chamber]);
}
