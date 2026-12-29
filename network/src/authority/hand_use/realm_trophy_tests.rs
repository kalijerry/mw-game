//! `realm_trophy` 单元测试：六种纪念台可摆可挖、解封前后右键回话、跨维度可读、
//! 不耗物品、以及 `machine:realm_memorial` 改为摆放完成。

use super::realm_map::trial_id;
use super::realm_trophy::{build_lines, plan_use};
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::fishing::Used;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_packs::quests::{default_layers, Book, Command, Event, QuestState};
use mw_packs::realm_trophy::{register_blocks, REALM_TROPHIES};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_sandbox::mapping::{block_for_item, drop_for_block};
use mw_session::PlayerId;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, NameTable, Registry};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state() -> AuthorityState {
    let mut reg = Registry::new();
    let stone = mw_world::BlockDef::solid("base:stone", 1);
    reg.register(stone).unwrap();
    let added = register_blocks(&mut reg).unwrap();
    assert_eq!(added, 6);
    assert_eq!(register_blocks(&mut reg).unwrap(), 0);
    let block_names: Vec<String> = (0..reg.len())
        .map(|i| reg.def(mw_world::BlockId(i as u32)).unwrap().name.clone())
        .collect();
    let names = NameTable::from_names(block_names);
    let items = Arc::new(NameTable::from_names(vec![]));
    let mut chunk = Chunk::default();
    let trophy_1 = reg.lookup("base:realm_trophy_1").unwrap();
    chunk.set(BlockPos::new(1, 1, 0).local(), trophy_1);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        names.clone(),
        BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        items,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let layers = default_layers(|_| true).unwrap();
    let (book, errors) = Book::build(&layers);
    assert!(errors.is_empty(), "{errors:?}");
    st.set_quest_book_for_test(book);
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"plate_steel","name":"钢板","category":"other"},
            {"key":"gear_steel","name":"钢齿轮","category":"other"},
            {"key":"control_board_t1","name":"一级控制板","category":"other"},
            {"key":"drive_t2","name":"二级驱动件","category":"other"},
            {"key":"cable_t2","name":"二级电缆","category":"other"},
            {"key":"control_board_t3","name":"三级控制板","category":"other"},
            {"key":"realm_trophy_1","name":"赤砂纪念台","category":"block"},
            {"key":"realm_trophy_2","name":"霜脉纪念台","category":"block"},
            {"key":"realm_trophy_3","name":"青岚纪念台","category":"block"},
            {"key":"realm_trophy_4","name":"雷纹纪念台","category":"block"},
            {"key":"realm_trophy_5","name":"暮辉纪念台","category":"block"},
            {"key":"realm_trophy_6","name":"星髓纪念台","category":"block"}
        ]}"#,
    )
    .unwrap();
    st.players = Players::new(Arc::new(reg), Arc::new(RecipeRegistry::default()));
    st
}

fn unseal(st: &mut AuthorityState, player: PlayerId, up_to: u8, done_ms: &[u64]) {
    st.with_quest_team_for_test(player, |book, progress| {
        for key in [
            "mat_gate_lattice",
            "gate_address_book",
            "gate_core_crystal",
            "gate_dial_crystal",
            "realm_map",
        ] {
            progress.observe_held(book, |item| u32::from(item == key), 0);
        }
        for n in 1..=up_to {
            let ms = done_ms[usize::from(n - 1)];
            progress
                .execute(
                    book,
                    player.0,
                    &Command::Submit { quest: trial_id(n) },
                    |_| 64,
                    ms,
                )
                .unwrap();
        }
    });
}

#[test]
fn all_six_trophies_place_break_and_stay_non_machine() {
    let mut reg = Registry::new();
    let added = register_blocks(&mut reg).unwrap();
    assert_eq!(added, 6);
    let items = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"realm_trophy_1","name":"赤砂纪念台","category":"block"},
            {"key":"realm_trophy_2","name":"霜脉纪念台","category":"block"},
            {"key":"realm_trophy_3","name":"青岚纪念台","category":"block"},
            {"key":"realm_trophy_4","name":"雷纹纪念台","category":"block"},
            {"key":"realm_trophy_5","name":"暮辉纪念台","category":"block"},
            {"key":"realm_trophy_6","name":"星髓纪念台","category":"block"}
        ]}"#,
    )
    .unwrap();
    for (i, (block, _)) in REALM_TROPHIES.iter().enumerate() {
        let key = format!("realm_trophy_{}", i + 1);
        let id = reg.lookup(block).expect(block);
        assert!(reg.is_solid(id) && !reg.is_opaque(id) && reg.is_usable(id));
        assert!(reg.body(id).is_none(), "{block} 不应登记为机器");
        assert_eq!(block_for_item(&reg, &key).as_deref(), Some(*block));
        assert_eq!(drop_for_block(&items, block).as_deref(), Some(key.as_str()));
    }
}

#[test]
fn right_click_shows_locked_then_unsealed_record_from_quest_definition() {
    let mut st = test_state();
    let p = PlayerId(9);
    let locked = build_lines(&st, p, 1);
    assert_eq!(locked.len(), 1);
    assert!(
        locked[0].contains("赤砂厅") && locked[0].contains("这个厅还没解封"),
        "{locked:?}"
    );

    let times = [125_000, 240_000, 300_000, 600_000, 900_000, 3_665_000];
    unseal(&mut st, p, 6, &times);

    let hall1 = build_lines(&st, p, 1);
    assert_eq!(hall1.len(), 3);
    assert!(hall1[0].contains("赤砂厅") && hall1[0].contains("已解封"));
    assert!(hall1[1].contains("2 分 05 秒"), "{}", hall1[1]);
    assert!(hall1[2].contains("钢板 ×60"), "{}", hall1[2]);

    let hall6 = build_lines(&st, p, 6);
    assert!(hall6[0].contains("星髓厅") && hall6[0].contains("已解封"));
    assert!(hall6[1].contains("1 时 01 分 05 秒"), "{}", hall6[1]);
    assert!(hall6[2].contains("三级控制板 ×8"), "{}", hall6[2]);

    // 摆在别的维度也能查看队伍解封记录。
    let other = DimensionId::parse("base:cinder").unwrap();
    st.route.dims.mount(other.clone());
    st.route.dims.switch(p, other).unwrap();
    let remote = build_lines(&st, p, 2);
    assert!(remote[0].contains("霜脉厅") && remote[2].contains("钢齿轮 ×40"));
}

#[test]
fn right_click_on_placed_trophy_is_quiet_and_handles_missing_quest() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = test_state();
    st.storage.save_dir = dir.path().to_path_buf();
    let p = PlayerId(9);
    let ticket = [2u8; 32];
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.players.admit(p, None, [0.5, 0.0, 0.5], 0);
    st.ensure_player(p, &ticket, 0).unwrap();
    let snap = st.players.snap_pose(p, st.player_pose(p));
    let (_, snapshot) = st
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
        .unwrap();
    let terrain = LocalTerrain::gather(
        snapshot,
        &st.catalog.block_table,
        &st.chunk_revs,
        [1, 1, 0],
        [1, 1, 0],
    );
    let drops = DropsSnap::new(None, 0);
    let chests = st.chests.snap_at(&[], 0);
    let rules = st.place_rules();
    let views = mw_actions::base::BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &chests,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    let used = plan_use(&mut st, &views, p, [1, 1, 0]).unwrap();
    assert!(matches!(used, Some(Used::Quiet(_))));
    let msgs = st.online.chat.poll_since(p, 0, 16).messages;
    assert_eq!(msgs.len(), 1);
    assert!(msgs[0].text.contains("这个厅还没解封"));
    assert!(plan_use(&mut st, &views, p, [0, 0, 0]).unwrap().is_none());

    // 没有启用的任务书时明确提示原因。
    let (empty_book, _) = Book::build(&[]);
    st.set_quest_book_for_test(empty_book);
    assert!(build_lines(&st, p, 1)[0].contains("未启用六厅试炼任务"));
}

#[test]
fn realm_memorial_completes_on_placing_any_trophy() {
    let mut st = test_state();
    let p = PlayerId(5);
    unseal(&mut st, p, 1, &[50_000]);
    for n in 1..=6u8 {
        let mut s = test_state();
        unseal(&mut s, p, 1, &[50_000]);
        let key = format!("realm_trophy_{n}");
        let done = s.with_quest_team_for_test(p, |book, progress| {
            let q = book.quest("machine:realm_memorial").unwrap();
            assert_eq!(progress.state(q), QuestState::Open);
            let done = progress.record(book, Event::Placed(&key), 60_000);
            assert_eq!(progress.state(q), QuestState::Done);
            done
        });
        assert!(done.contains(&"machine:realm_memorial".to_owned()), "{key}");
    }
}
