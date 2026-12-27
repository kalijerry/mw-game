//! 农场管理器单机与权威账本对拍、后期菜肴灶台分类翻页与出货盘接线。

use super::super::domain_tests::registry;
use super::super::*;
use super::agri::all_plan;
use super::TERMINAL;
use crate::authority::pack_wire;
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};
use std::collections::BTreeMap;

fn surround_chunks(chunk: Chunk) -> (BTreeMap<ChunkPos, Chunk>, BTreeMap<[Coord; 3], u64>) {
    let mut chunks = BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]);
    let mut revs = BTreeMap::from([([0, 0, 0], 1)]);
    // 农场管理器向四向各读 14 格边框，补齐周围空区块以免越出 (0,0,0) 返回“?”。
    for cx in -1..=1 {
        for cz in -1..=1 {
            if cx != 0 || cz != 0 {
                chunks.insert(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
                revs.insert([cx, 0, cz], 1);
            }
        }
    }
    (chunks, revs)
}

#[test]
fn farm_manager_outputs_match_standalone_world() {
    let mut solo = mw_packs::pack_sites()
        .modules
        .build(mw_runtime::WorldConfig::default())
        .unwrap();
    let target = mw_packs::FARM_MANAGER_ID;
    let send = |w: &mut mw_runtime::World, op: u64, cmd: &str| {
        w.submit(mw_runtime::RawCmd {
            target: target.into(),
            player: 1,
            op,
            expected_revision: w.revision(target).unwrap(),
            payload: cmd.as_bytes().to_vec(),
        })
        .unwrap();
    };
    let at_s = format!("{} {} {}", TERMINAL.x, TERMINAL.y, TERMINAL.z);
    send(&mut solo, 1, &format!("place {at_s}"));
    let names: Vec<&str> = (0..56)
        .map(|i| {
            let (dir, step) = (i / 14, i % 14);
            if (dir == 0 || dir == 2) && step < 4 {
                "base:farm_frame"
            } else {
                "other"
            }
        })
        .collect();
    send(&mut solo, 2, &format!("world {at_s} 0 {}", names.join(" ")));
    send(&mut solo, 3, &format!("store {at_s} farm_module_tree_t2 1"));
    send(&mut solo, 4, &format!("zone {at_s} 0 base:sapling_oak"));
    send(&mut solo, 5, &format!("supply {at_s} 9 1000"));
    solo.advance(300_000).unwrap();
    let (_, views) = solo.snapshot::<mw_mod_farm::FarmManagerSnapshot>().unwrap();
    let solo_out = views
        .get(&mw_runtime::BlockPos::new(
            TERMINAL.x, TERMINAL.y, TERMINAL.z,
        ))
        .unwrap()
        .outputs
        .clone();

    let mut reg = registry();
    let mut chunk = Chunk::filled(AIR);
    let mgr = reg.lookup("base:farm_manager_t2").unwrap_or_else(|| {
        reg.register(BlockDef::solid("base:farm_manager_t2", 0))
            .unwrap()
    });
    let frame = reg
        .lookup("base:farm_frame")
        .unwrap_or_else(|| reg.register(BlockDef::solid("base:farm_frame", 0)).unwrap());
    chunk.set(TERMINAL.local(), mgr);
    for step in 1..=4 {
        chunk.set(TERMINAL.offset([step, 0, 0]).local(), frame);
        chunk.set(TERMINAL.offset([0, 0, step]).local(), frame);
    }
    let (items, recipes) = pack_wire::build(&all_plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).unwrap();
    let (chunks, revs) = surround_chunks(chunk);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks,
    };
    host.step(&snap, &revs, 0).unwrap();
    let sites = host.state_mut().sites.as_mut().unwrap();
    let mv_before = sites
        .snapshot::<mw_mod_farm::FarmManagerSnapshot>()
        .unwrap()
        .get(&mw_runtime::BlockPos::new(
            TERMINAL.x, TERMINAL.y, TERMINAL.z,
        ))
        .unwrap()
        .clone();
    assert_eq!(mv_before.cells, 9);
    sites
        .command(target, "store", TERMINAL, "farm_module_tree_t2 1")
        .unwrap();
    sites
        .command(target, "zone", TERMINAL, "0 base:sapling_oak")
        .unwrap();
    sites.command(target, "supply", TERMINAL, "9 1000").unwrap();
    host.step(&snap, &revs, 300_000).unwrap();
    let tray: BTreeMap<String, u64> = host
        .state_mut()
        .site_tray(TERMINAL)
        .into_iter()
        .map(|(k, n)| (format!("base:{k}"), u64::from(n)))
        .collect();
    assert!(!solo_out.is_empty(), "农场管理器 300 秒后应有林木产出");
    assert_eq!(tray, solo_out, "权威服务端出货账本应与单机逐位一致");
}

#[test]
fn kitchen_ships_later_dish_to_tray_and_pages_categories() {
    let mut reg = registry();
    let stove = reg
        .lookup("base:stove_hub")
        .unwrap_or_else(|| reg.register(BlockDef::solid("base:stove_hub", 0)).unwrap());
    let (items, recipes) = pack_wire::build(&all_plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).unwrap();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), stove);
    let (chunks, revs) = surround_chunks(chunk);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks,
    };
    host.step(&snap, &revs, 0).unwrap();
    // “装蒸笼”任务靠这个计数：炊具不是方块，装进灶台记一次。
    let at = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let ware = |host: &FactoryHost| host.quest_tally(at, Err("cookware_steamer")).expect("灶台");
    assert_eq!(ware(&host), ("kitchen:ware/cookware_steamer".to_owned(), 0));
    let sites = host.state_mut().sites.as_mut().unwrap();
    sites
        .command(
            mw_packs::KITCHEN_SITES_ID,
            "store",
            TERMINAL,
            "cookware_steamer 1",
        )
        .unwrap();
    host.step(&snap, &revs, 500).unwrap();
    assert_eq!(ware(&host).1, 1);
    let sites = host.state_mut().sites.as_mut().unwrap();
    let views = sites.snapshot::<mw_mod_diet::KitchenSnapshot>().unwrap();
    let k = views
        .get(&mw_runtime::BlockPos::new(
            TERMINAL.x, TERMINAL.y, TERMINAL.z,
        ))
        .unwrap();
    let (dish, need) = k
        .dishes()
        .into_iter()
        .find(|(d, _)| mw_mod_diet::is_later_dish(d))
        .expect("蒸笼下应有后期菜肴");
    let needed: Vec<(String, u32)> = mw_mod_diet::parts(need)
        .map(|(i, n)| (i.to_owned(), n))
        .collect();
    for (item, n) in needed {
        sites
            .command(
                mw_packs::KITCHEN_SITES_ID,
                "store",
                TERMINAL,
                &format!("{item} {n}"),
            )
            .unwrap();
    }
    sites
        .command(mw_packs::KITCHEN_SITES_ID, "cook", TERMINAL, dish)
        .unwrap();
    host.step(&snap, &revs, 1_000).unwrap();
    let page = mw_packs::SitePage::decode(
        &host
            .window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z])
            .unwrap(),
    )
    .unwrap();
    assert!(page.rows.iter().any(|(k, _)| k == "kitchen_page"));
    assert!(page.rows.iter().any(|(k, _)| k == "kitchen_later"));
    assert!(
        page.actions
            .iter()
            .any(|a| a.key == format!("take:{dish}:1")),
        "做好的后期菜肴应出现在出货盘取出按钮里: {:?}",
        page.actions
    );
}
