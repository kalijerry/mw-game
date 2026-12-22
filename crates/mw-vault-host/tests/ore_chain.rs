//! 1 亿档整条链（铁这一支）：一型钻机在矿根上挖矿，经库网进并行熔炉，锭再经库网进致密压缩机。
//!
//! 期望值手算：一型钻机每秒 1000 件，默认第 0 种矿根铁占七成，即每秒 700 块铁矿。
//! 熔炉走二型熔炼配方，3 块矿出 2 块锭（另出 1 份炉渣）。储能塔核心要 2304 颗铁核、即 2304 万块锭，
//! 合 3456 万块矿，单钻要 49372 秒（约 13.7 小时）。熔炉一型每批 4096、压缩机每批最多 64 万锭，
//! 都快过钻机，只在末尾多出在制的几批时间。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_mod_vault::disk_for;
use mw_power::SourceKind;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::VaultNet;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

const DRILL: BlockPos = at(4, 4, 8);
const FURNACE: BlockPos = at(8, 4, 8);
const PRESS: BlockPos = at(12, 4, 8);
const SOURCES: [BlockPos; 3] = [at(2, 4, 8), at(14, 4, 8), at(8, 1, 8)];
const TERM: BlockPos = at(4, 4, 7);

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_worldgen::palette::Palette::register(&mut reg).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    mw_vault::register_vault_blocks(&mut reg).unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    reg
}

fn blocks() -> Vec<(BlockPos, &'static str)> {
    let mut out = vec![
        (at(4, 3, 8), "ore_root_0"),
        (DRILL, "bulk_drill_t1"),
        (at(3, 4, 8), "cable_t5"),
        (at(13, 4, 8), "cable_t5"),
        (PRESS, "dense_compressor"),
        (FURNACE, "bulk_furnace_t1"),
        // 钻机：导入。熔炉在角上露三面：正面导出、左侧导入、底下电缆。压缩机：正面导出、背面导入。
        (TERM, "vault_port_in"),
        (at(8, 4, 7), "vault_port_out"),
        (at(7, 4, 8), "vault_port_in"),
        (at(8, 3, 8), "cable_t5"),
        (at(8, 2, 8), "cable_t5"),
        (at(12, 4, 7), "vault_port_out"),
        (at(12, 4, 9), "vault_port_in"),
        (at(4, 5, 6), "vault_rack"),
        (at(7, 4, 7), "vault_line_light"),
    ];
    out.extend((4..=12).map(|x| (at(x, 4, 6), "vault_line_light")));
    out.extend((6..=9).map(|z| (at(12, 5, z), "vault_line_light")));
    for (x, y, z) in
        (8..=10).flat_map(|x| (4..=6).flat_map(move |y| (8..=10).map(move |z| (x, y, z))))
    {
        if at(x, y, z) != FURNACE {
            out.push((at(x, y, z), "bulk_furnace_casing"));
        }
    }
    out
}

#[test]
fn iron_for_the_first_tier_flows_from_the_vein_to_dense_cores() {
    let reg = registry();
    let (items, mut recipes) = mw_content::default_items().unwrap();
    let catalog = mw_content::default_items().unwrap().0;
    let mut rows = mw_content::endgame_recipes::endgame_recipes().unwrap();
    rows.retain(|r| r["id"] == "shardm_endgame_dense_dense_core_iron");
    let text = serde_json::json!({ "recipes": rows }).to_string();
    for recipe in mw_items::RecipeRegistry::from_json(&items, &text)
        .unwrap()
        .all()
    {
        recipes.add(recipe.clone()).unwrap();
    }
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();

    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let spec = SiteSpec {
        tier: 5,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 1000,
        },
    };
    let sites = SOURCES.map(|p| (p, spec));
    state
        .industry
        .shop
        .factory
        .set_site_terminals_for("test", &sites);
    for (pos, name) in blocks() {
        world.set_block(pos, reg.lookup(&format!("base:{name}")).unwrap());
    }
    let events = world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    state.on_events(&world, &events, &mut chests);
    assert_eq!(state.bulk_furnaces.runs(FURNACE), Some(4096));
    let factory = &mut state.industry.shop.factory;
    for source in SOURCES {
        let i = factory.power.site_source(source).unwrap();
        factory.plant.grid_mut().set_free_output(i, 1000);
    }

    let mut net = VaultNet::new(&reg);
    net.apply(&world, &events, &events);
    for slot in 0..6 {
        net.racks()
            .insert(at(4, 5, 6), slot, disk_for("vault_disk_7").unwrap())
            .unwrap();
    }
    let id = |key: &str| catalog.id(key).unwrap();
    net.use_port(at(8, 4, 7), "base:vault_port_out", Some(id("iron_ore")));
    net.use_port(at(12, 4, 7), "base:vault_port_out", Some(id("iron_ingot")));

    let core = id("dense_core_iron").0;
    let mut seconds = 0;
    while seconds < 52_000 {
        net.tick_orders(Some(&mut state), &world, &catalog, 1000);
        state.advance(1000).unwrap();
        seconds += 1;
        if seconds % 100 == 0 && net.stock(TERM).unwrap().total(Medium::Item, core) >= 2304 {
            break;
        }
    }
    let stock = net.stock(TERM).unwrap();
    let count = |key: &str| stock.total(Medium::Item, id(key).0);
    eprintln!(
        "{seconds}s core {} ore {} ingot {} copper {} zinc {}",
        count("dense_core_iron"),
        count("iron_ore"),
        count("iron_ingot"),
        count("copper_ore"),
        count("zinc_ore")
    );
    assert!(count("dense_core_iron") >= 2304);
    // 手算下限 49372 秒；在制的几批最多再拖几百秒。
    assert!((49_300..=49_900).contains(&seconds), "{seconds}");
}
