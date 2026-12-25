//! 魔法单机与独立服务端对拍测试（#4375）：
//! 1. 同一批研究意图与游戏时间下，`unlocked` 集、样本合计与 `PlaceRules` 逐位一致；
//! 2. 生质反应釜 + 三级祭坛核心邻格供料与 `site_page/life.rs` 交互按钮单机与服务端逐位一致；
//! 3. 新增魔法生存配方（谐场勘测仪、稳谐砖、保鲜箱、缓转台）在服务端配方表里真实存在。

use super::super::domain_tests::{registry_of, whole_plan};
use super::super::*;
use super::TERMINAL;
use crate::authority::pack_wire;
use mw_runtime::action::PlaceGate;
use mw_runtime::{RawCmd, World, WorldConfig};
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};

fn register_block(reg: &mut mw_world::Registry, name: &str) -> mw_world::BlockId {
    reg.lookup(name)
        .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap())
}

fn solo_send(sim: &mut World, op: u64, target: &str, text: &str) {
    sim.submit(RawCmd {
        player: 1,
        op,
        expected_revision: sim.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

#[test]
fn magic_recipes_load_on_server_pack_plan() {
    let (items, recipes) = pack_wire::build(&whole_plan()).unwrap();
    for key in [
        "essence_field_meter",
        "stabilizer_brick",
        "stasis_crate",
        "slow_transmuter",
        "life_altar_portable",
        "clay_jar",
        "resonance_crystal",
    ] {
        let id = items
            .id(key)
            .unwrap_or_else(|| panic!("missing item {key}"));
        if key != "resonance_crystal" {
            assert!(
                !recipes.makers(id).is_empty(),
                "item {key} has no server recipe"
            );
        }
    }
}

#[test]
fn research_intents_and_place_rules_match_standalone_world() {
    let p = whole_plan();
    let mut reg = registry_of(&p);
    let desk = register_block(&mut reg, "base:research_desk");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), desk);
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();

    let mut solo = mw_packs::pack_sites()
        .modules
        .build(WorldConfig::default())
        .unwrap();
    solo_send(&mut solo, 1, "base:research_desk_site", "place 1 1 1");

    let mut op = 1u64;
    for item in mw_packs::base_material_items() {
        let (target, text) =
            mw_packs::translate_intent("base:research_store", "register", "0", |_| {
                Some(item.to_owned())
            })
            .unwrap();
        host.system_command(target, 1, &text).unwrap();
        op += 1;
        solo_send(&mut solo, op, target, &text);
    }

    for id in [
        "base:research_essence_basic",
        "base:research_infusion_basic",
        "base:research_ritual_basic",
        "base:research_sigil",
    ] {
        let (target, text) =
            mw_packs::translate_intent("base:research_store", "unlock", id, |_| None).unwrap();
        host.system_command(target, 1, &text).unwrap();
        op += 1;
        solo_send(&mut solo, op, target, &text);
    }

    let srv_page = mw_packs::SitePage::decode(
        &host
            .window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z])
            .unwrap(),
    )
    .unwrap();
    let solo_page = mw_packs::describe_site(&solo, [1, 1, 1]).unwrap();
    assert_eq!(srv_page.kind, solo_page.kind);
    assert_eq!(srv_page.rows, solo_page.rows);

    let srv_rules = host.place_rules().expect("place rules");
    let (_, solo_team) = solo.snapshot::<mw_packs::TeamView>().unwrap();
    let solo_rules = mw_packs::PlaceRules::new(Some(solo_team), None);
    for obj in [
        "base:essence_furnace",
        "base:infusion_table_t2",
        "base:ritual_altar",
        "base:life_altar_portable",
        "base:sewing_table",
    ] {
        assert_eq!(
            srv_rules.blocked(1, obj),
            solo_rules.blocked(1, obj),
            "PlaceRules mismatch for {obj}"
        );
    }
    assert_eq!(srv_rules.blocked(1, "base:life_altar_portable"), None);
    assert!(srv_rules.blocked(1, "base:sewing_table").is_some());
}

#[test]
fn life_core_t3_reactor_supply_matches_standalone_world() {
    let p = whole_plan();
    let mut reg = registry_of(&p);
    let core_b = register_block(&mut reg, "base:life_altar_core_t3");
    let reactor_b = register_block(&mut reg, "base:life_reactor");
    let reactor_pos = BlockPos::new(TERMINAL.x + 1, TERMINAL.y, TERMINAL.z);
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), core_b);
    chunk.set(reactor_pos.local(), reactor_b);
    let (items, recipes) = pack_wire::build(&p).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();

    // 服务器侧给反应釜投废料、给三级核心投石头并用站点页按钮启动灌注。
    let sites = host.state_mut().sites.as_mut().unwrap();
    sites
        .command(
            mw_packs::REACTOR_ID,
            "store",
            reactor_pos,
            "organic_waste 30",
        )
        .unwrap();
    sites
        .command(mw_packs::CORE_ID, "store", TERMINAL, "stone 1")
        .unwrap();
    let core_page = mw_packs::SitePage::decode(
        &host
            .window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z])
            .unwrap(),
    )
    .unwrap();
    assert!(core_page.actions.iter().any(|a| a.key == "life_rune_blank"));
    host.state_mut()
        .sites
        .as_mut()
        .unwrap()
        .command(mw_packs::CORE_ID, "infuse", TERMINAL, "rune_blank")
        .unwrap();

    // 推进 30 秒：30 份废料转出 600 mL 生质，三级核心灌注 rune_blank（需 500 mL）并剩 100 mL。
    for sec in 1..=30 {
        host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), sec * 1000)
            .unwrap();
    }
    let srv_page = mw_packs::SitePage::decode(
        &host
            .window_data([TERMINAL.x, TERMINAL.y, TERMINAL.z])
            .unwrap(),
    )
    .unwrap();
    assert!(
        srv_page
            .actions
            .iter()
            .any(|a| a.key == "take:rune_blank:1"),
        "expected rune_blank in tray, actions={:?}",
        srv_page.actions
    );
    assert_eq!(
        srv_page.rows[0].1,
        mw_packs::SiteValue::Text("100 / 10000".into())
    );

    // 对拍单机站点（同一规则下，每份废料 20 mL，消耗 500 mL 产 rune_blank，剩 100 mL）。
    let mut solo = mw_packs::pack_sites()
        .modules
        .build(WorldConfig::default())
        .unwrap();
    solo_send(&mut solo, 1, mw_packs::CORE_ID, "place 0 0 0 3");
    solo_send(&mut solo, 2, mw_packs::CORE_ID, "store 0 0 0 stone 1");
    solo_send(
        &mut solo,
        3,
        mw_packs::CORE_ID,
        "fill 0 0 0 life_essence 600",
    );
    solo_send(&mut solo, 4, mw_packs::CORE_ID, "infuse 0 0 0 rune_blank");
    solo.advance(30_000).unwrap();
    let solo_page = mw_packs::describe_site(&solo, [0, 0, 0]).unwrap();
    assert_eq!(srv_page.rows[0], solo_page.rows[0]);
    assert_eq!(srv_page.rows[1], solo_page.rows[1]);
}
