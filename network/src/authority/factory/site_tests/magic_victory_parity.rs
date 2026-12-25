//! 魔法谐质网与通关里程碑的单机/独立服务端对拍测试（#4375）。

use super::super::domain_tests::{registry_of, whole_plan};
use super::super::magic_victory::format_magic_victory;
use super::super::*;
use super::TERMINAL;
use crate::authority::pack_wire;
use mw_packs::magic_progress::VICTORY_CORE_RESEARCHES;
use mw_packs::{
    base_material_items, describe_site, magic_victory_snapshot, pack_sites, translate_intent,
    EssenceNetView, MagicVictorySettled, SitePage, ESSENCE_NET_ID, MAGIC_VICTORY_ID,
};
use mw_runtime::{RawCmd, World, WorldConfig};
use mw_save::{ChunkStore as _, DirStore};
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};

const RESEARCH_ID: &str = "base:research_store";
const MILESTONES: [&str; 7] = [
    "extracted",
    "infused",
    "wand_assembled",
    "network_order_done",
    "field_core_placed",
    "altar_infused",
    "ritual_done",
];

fn register_block(reg: &mut mw_world::Registry, name: &str) -> mw_world::BlockId {
    reg.lookup(name)
        .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap())
}

pub(super) fn solo_send(sim: &mut World, op: u64, target: &str, text: &str) {
    sim.submit(RawCmd {
        player: 1,
        op,
        expected_revision: sim.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

pub(super) fn snap_with(reg: &mut mw_world::Registry, block_name: &str) -> TerrainSnapshot {
    let id = register_block(reg, block_name);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), id);
    TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    }
}

pub(super) fn revs() -> BTreeMap<[Coord; 3], u64> {
    BTreeMap::from([([0, 0, 0], 1)])
}

#[test]
fn essence_net_stock_and_terminal_page_match_standalone_world() {
    let p = whole_plan();
    let mut reg = registry_of(&p);
    let snap = snap_with(&mut reg, "base:essence_terminal");
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    host.step(&snap, &revs(), 0).unwrap();

    let mut solo = pack_sites().modules.build(WorldConfig::default()).unwrap();
    let pos = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let coord = format!("{} {} {}", pos[0], pos[1], pos[2]);
    solo_send(&mut solo, 1, ESSENCE_NET_ID, &format!("place {coord}"));

    for (i, (op, args)) in [
        ("insert", "rigid 24"),
        ("insert", "flow 12"),
        ("order", "1 rigid 8"),
    ]
    .into_iter()
    .enumerate()
    {
        host.state_mut()
            .sites
            .as_mut()
            .unwrap()
            .command(ESSENCE_NET_ID, op, TERMINAL, args)
            .unwrap();
        let text = format!("{op} {coord} {args}");
        solo_send(&mut solo, (i + 2) as u64, ESSENCE_NET_ID, &text);
    }

    host.step(&snap, &revs(), 2_000).unwrap();
    solo.advance(2_000).unwrap();

    let srv_net = host
        .state_mut()
        .sites
        .as_ref()
        .unwrap()
        .snapshot::<EssenceNetView>()
        .unwrap();
    let (_, solo_net) = solo.snapshot::<EssenceNetView>().unwrap();
    assert_eq!(srv_net.terminals, solo_net.terminals);

    let srv_page = SitePage::decode(&host.window_data(pos).unwrap()).unwrap();
    let solo_page = describe_site(&solo, pos).unwrap();
    assert_eq!(srv_page.kind, solo_page.kind);
    assert_eq!(srv_page.rows, solo_page.rows);
}

#[test]
fn magic_victory_milestones_split_steps_and_reload_match_standalone_world() {
    let p = whole_plan();
    let mut reg = registry_of(&p);
    let snap = snap_with(&mut reg, "base:life_altar_core_t3");
    let dir = tempfile::tempdir().unwrap();
    let mut store = DirStore::create(dir.path(), &reg, Default::default()).unwrap();
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 0).expect("factory");
    host.step(&snap, &revs(), 0).unwrap();

    let mut solo = pack_sites().modules.build(WorldConfig::default()).unwrap();
    let mut op = 1u64;
    let place = format!("place {} {} {} 3", TERMINAL.x, TERMINAL.y, TERMINAL.z);
    solo_send(&mut solo, op, mw_packs::CORE_ID, &place);
    let mut send_both = |target: &str, text: &str| {
        host.system_command(target, 1, text).unwrap();
        op += 1;
        solo_send(&mut solo, op, target, text);
    };
    for item in base_material_items() {
        let (target, text) =
            translate_intent(RESEARCH_ID, "register", "0", |_| Some(item.to_owned())).unwrap();
        send_both(target, &text);
    }
    for &id in VICTORY_CORE_RESEARCHES {
        let (target, text) = translate_intent(RESEARCH_ID, "unlock", id, |_| None).unwrap();
        send_both(target, &text);
    }
    send_both(MAGIC_VICTORY_ID, "survey 9");
    send_both(MAGIC_VICTORY_ID, "crystal");
    send_both(MAGIC_VICTORY_ID, "ritual 1");
    for key in MILESTONES {
        send_both(MAGIC_VICTORY_ID, &format!("milestone {key}"));
    }
    send_both(MAGIC_VICTORY_ID, "stable_target 5000");

    for sec in 1..=5 {
        host.step(&snap, &revs(), sec * 1_000).unwrap();
    }
    solo.advance(5_000).unwrap();

    let prog = host.magic_progress().unwrap();
    assert_eq!(prog.milestones_done, 7);
    assert!(prog.stable_reached);
    let srv_v = host.magic_victory_snapshot().unwrap();
    let solo_v = magic_victory_snapshot(&solo).unwrap();
    assert_eq!(srv_v, solo_v);
    assert!(srv_v.settled);
    assert_eq!(srv_v.settled_at_ms, Some(5_000));
    assert_eq!(srv_v.completed_count, 5);
    assert_eq!(srv_v.latched, [true; 5]);

    let ev = host.take_magic_victory_event().unwrap();
    assert_eq!(
        ev,
        MagicVictorySettled {
            settled_at_ms: 5_000,
            completed_count: 5,
        }
    );
    assert_eq!(format_magic_victory(&ev), "magic_victory:5000:5");
    assert!(host.take_magic_victory_event().is_none());

    store.begin_batch();
    host.save(&mut store).unwrap();
    store.flush().unwrap();
    drop((host, store));

    let mut store = DirStore::open(dir.path(), &reg).unwrap();
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host =
        FactoryHost::open(&reg, items, &recipes, 1, Some(&mut store), 5_000).expect("reopen");
    host.step(&snap, &revs(), 6_000).unwrap();
    let after = host.magic_victory_snapshot().unwrap();
    assert!(after.settled);
    assert_eq!(after.settled_at_ms, Some(5_000));
    assert!(host.take_magic_victory_event().is_none());
}
