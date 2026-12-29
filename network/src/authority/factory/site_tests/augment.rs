//! 改装舱在服务端的站点页、按钮装卸、相邻析谐炉供料与存档往返。

use super::super::domain_tests;
use super::{host_with_block, FactoryHost, TERMINAL};
use crate::authority::{pack_wire, TerrainSnapshot};
use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
use mw_packs::{SitePage, SiteValue, AUGMENT_BLOCK, AUGMENT_ID};
use mw_save::{ChunkStore as _, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, AIR};
use std::collections::BTreeMap;

fn page(host: &FactoryHost) -> SitePage {
    let data = host.window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z]);
    SitePage::decode(&data.expect("改装舱站点页")).expect("可解码")
}

fn press(host: &mut FactoryHost, key: &str) {
    let intent = Intent {
        expect_rev: None,
        op: FactoryOp {
            kind: Kind::Configure,
            pos: [TERMINAL.x, TERMINAL.y, TERMINAL.z],
            item: format!("site:{key}"),
            n: 1,
        },
    };
    let checked = check_in(&host.view(), &intent).unwrap();
    let mut stage = FactoryStage::default();
    apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
    host.commit(&stage).unwrap();
}

fn fill(host: &mut FactoryHost, essence: &str, amount: u32) {
    host.state_mut()
        .sites
        .as_mut()
        .unwrap()
        .command(AUGMENT_ID, "fill", TERMINAL, &format!("{essence} {amount}"))
        .unwrap();
}

#[test]
fn augment_pod_installs_rejects_when_full_and_refunds_on_server() {
    let (mut host, _) = host_with_block(AUGMENT_BLOCK);
    assert_eq!(page(&host).kind, "augment_pod");

    for (e, n) in [
        ("rigid", 30),
        ("flow", 20),
        ("heat", 20),
        ("tough", 20),
        ("cast", 10),
    ] {
        fill(&mut host, e, n);
    }

    press(&mut host, "augment_install_load_ext");
    press(&mut host, "augment_install_night_vision");
    press(&mut host, "augment_install_high_jump");
    press(&mut host, "augment_install_heat_resist");
    assert_eq!(host.take_site_refusal(), None);

    let full = page(&host);
    assert!(full
        .rows
        .contains(&("augment_slots".into(), SiteValue::Text("5 / 5".into()))));
    assert!(full.rows.contains(&(
        "augment_load_ext".into(),
        SiteValue::Key("augment_on".into())
    )));

    press(&mut host, "augment_remove_load_ext");
    assert_eq!(host.take_site_refusal(), None);
    let after = page(&host);
    assert!(after
        .rows
        .contains(&("augment_slots".into(), SiteValue::Text("3 / 5".into()))));
    assert!(after
        .rows
        .contains(&("augment_rigid".into(), SiteValue::Text("15 / 100".into()))));
    assert!(after
        .rows
        .contains(&("augment_cast".into(), SiteValue::Text("5 / 100".into()))));

    press(&mut host, "augment_install_load_ext");
    assert_eq!(host.take_site_refusal().as_deref(), Some("刚不够"));

    // 再补满重新装满 5 槽后，直接命令再装任意项目应提示“改装槽已满”。
    fill(&mut host, "rigid", 15);
    fill(&mut host, "cast", 5);
    press(&mut host, "augment_install_load_ext");
    let err = host
        .state_mut()
        .sites
        .as_mut()
        .unwrap()
        .command(AUGMENT_ID, "install", TERMINAL, "night_vision")
        .unwrap_err();
    assert_eq!(err, "改装槽已满");
}

#[test]
fn augment_pod_draws_from_adjacent_furnace_and_persists() {
    let plan = domain_tests::whole_plan();
    let mut reg = domain_tests::registry_of(&plan);
    for name in [AUGMENT_BLOCK, "base:essence_furnace"] {
        if reg.lookup(name).is_none() {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
    }
    let furnace_at = BlockPos::new(TERMINAL.x + 1, TERMINAL.y, TERMINAL.z);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), reg.lookup(AUGMENT_BLOCK).unwrap());
    chunk.set(
        furnace_at.local(),
        reg.lookup("base:essence_furnace").unwrap(),
    );
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);

    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 0).expect("factory");
    host.step(&snap, &revs, 0).unwrap();

    // 析谐炉先放料再通电，推进结束后再走一步宿主让 watch_needs 自动吸走刚。
    {
        let sites = host.state_mut().sites.as_mut().unwrap();
        sites
            .command(mw_packs::FURNACE_ID, "store", furnace_at, "quartz 1")
            .unwrap();
        sites
            .command(mw_packs::FURNACE_ID, "power", furnace_at, "1")
            .unwrap();
        sites.advance(30_000).unwrap();
    }
    host.step(&snap, &revs, 1).unwrap();
    let drawn = page(&host);
    assert!(
        drawn
            .rows
            .contains(&("augment_rigid".into(), SiteValue::Text("8 / 100".into()))),
        "{drawn:?}"
    );

    fill(&mut host, "tough", 10);
    press(&mut host, "augment_install_night_vision");
    let before = page(&host);

    store.begin_batch();
    host.save(&mut store).unwrap();
    store.flush().unwrap();
    drop((host, store));

    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let (items, recipes) = pack_wire::build(&plan).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 30_001).expect("factory");
    host.step(&snap, &revs, 30_001).unwrap();
    assert_eq!(page(&host), before);
}
