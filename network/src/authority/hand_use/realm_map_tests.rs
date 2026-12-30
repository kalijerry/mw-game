//! `realm_map` 单元测试：未解封、解封一厅（含部分交付）、六厅全解封、跨维度、无矿厅及不扣物品。

use super::realm_map::{altar_pos, build_lines, plan_use, trial_id, ITEM_KEY};
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::fishing::Used;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_items::{ItemId, ItemRegistry, RecipeRegistry};
use mw_packs::quests::{default_layers, Book, Command};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{BlockPos, Chunk, ChunkPos, NameTable};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state(chunks: BTreeMap<ChunkPos, Chunk>) -> AuthorityState {
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let items = Arc::new(NameTable::from_names(vec![]));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names.clone(), chunks));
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
            {"key":"realm_map","name":"六厅引路图","category":"other"},
            {"key":"plate_steel","name":"钢板","category":"other"},
            {"key":"gear_steel","name":"钢齿轮","category":"other"}
        ]}"#,
    )
    .unwrap();
    st.players = Players::new(Arc::new(reg), Arc::new(RecipeRegistry::default()));
    st
}

fn give_held(st: &mut AuthorityState, player: PlayerId, key: &str) -> ItemId {
    let id = st.players.registry().id(key).unwrap();
    let stage = st
        .players
        .plan_all(
            player,
            vec![mw_mod_player::Op::Give {
                key: mw_runtime::action::ResKey::plain(key.to_owned()),
                count: 1,
            }],
        )
        .unwrap();
    st.players.commit_player(player, stage, 0);
    let held = st.players.core(player).unwrap().active().held().unwrap();
    assert_eq!(held.item, id);
    id
}

#[test]
fn realm_map_reports_unsealed_partial_and_all_done() {
    let mut st = test_state(BTreeMap::from([(ChunkPos::new(0, 0, 0), Chunk::default())]));
    let p = PlayerId(7);
    let lines = build_lines(&st, p, [0, 64, 0]);
    assert_eq!(lines.len(), 7);
    assert!(lines[0].contains("已解封 0/6") && lines[0].contains("东方约 776 格"));
    assert!(lines[1].contains("未解封") && lines[1].contains("钢板 0/60"));
    assert!(lines[1].contains("(776,25,8)"), "{}", lines[1]);

    st.with_quest_team_for_test(p, |book, progress| {
        for key in [
            "mat_gate_lattice",
            "gate_address_book",
            "gate_core_crystal",
            "gate_dial_crystal",
            "realm_map",
        ] {
            progress.observe_held(book, |item| u32::from(item == key), 0);
        }
        let r = progress
            .execute(
                book,
                p.0,
                &Command::Submit { quest: trial_id(1) },
                |_| 64,
                1,
            )
            .unwrap();
        assert!(!r.take.iter().any(|(k, _)| k == ITEM_KEY));
        let _ = progress.execute(
            book,
            p.0,
            &Command::Submit { quest: trial_id(2) },
            |_| 10,
            2,
        );
    });
    let lines = build_lines(&st, p, [792, 25, 0]);
    assert!(lines[0].contains("已解封 1/6") && lines[0].contains("第2厅"));
    assert!(lines[0].contains("南方约 8 格"), "{}", lines[0]);
    assert!(lines[1].contains("已解封") && lines[1].contains("钢板 60/60"));
    assert!(lines[2].contains("未解封") && lines[2].contains("钢齿轮 10/40"));

    st.with_quest_team_for_test(p, |book, progress| {
        for n in 2..=6 {
            let cmd = Command::Submit { quest: trial_id(n) };
            progress
                .execute(book, p.0, &cmd, |_| 64, u64::from(n))
                .unwrap();
        }
    });
    let lines = build_lines(&st, p, [792, 25, 8]);
    assert!(lines[0].contains("已解封 6/6") && lines[0].contains("全部解封"));
    assert!(lines[1..].iter().all(|l| l.contains("已解封")));
}

#[test]
fn realm_map_handles_other_dim_and_missing_halls() {
    let st = test_state(BTreeMap::from([(ChunkPos::new(0, 0, 0), Chunk::default())]));
    let p = PlayerId(7);
    let other = DimensionId::parse("base:cinder").unwrap();
    st.route.dims.mount(other.clone());
    st.route.dims.switch(p, other).unwrap();
    assert!(build_lines(&st, p, [0, 64, 0])[0].contains("矿厅在主世界地下"));

    let mut st = st;
    st.route.dims.switch(p, DimensionId::main()).unwrap();
    st.server.world_info.2 = "flat".to_owned();
    assert!(build_lines(&st, p, [0, 64, 0])[0].contains("没有矿厅"));

    let empty: BTreeMap<_, _> = (1..=6u8)
        .map(|n| {
            let [x, y, z] = altar_pos(n);
            (BlockPos::new(x, y, z).chunk(), Chunk::default())
        })
        .collect();
    let st2 = test_state(empty);
    assert!(build_lines(&st2, p, [0, 64, 0])[0].contains("没有矿厅"));
}

#[test]
fn realm_map_right_click_is_quiet_and_keeps_item() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = test_state(BTreeMap::from([(ChunkPos::new(0, 0, 0), Chunk::default())]));
    st.storage.save_dir = dir.path().to_path_buf();
    let p = PlayerId(7);
    let ticket = [1u8; 32];
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.players.admit(p, None, [0.0, 64.0, 0.0], 0);
    st.ensure_player(p, &ticket, 0).unwrap();
    let id = give_held(&mut st, p, ITEM_KEY);
    let snap = st.players.snap_pose(p, st.player_pose(p));
    let terrain = LocalTerrain::empty(&st.catalog.block_table);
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
    let used = plan_use(&mut st, &views, p, [0, 64, 0]).unwrap();
    assert!(matches!(used, Some(Used::Quiet(_))));
    let msgs = st.online.chat.poll_since(p, 0, 64).messages;
    assert_eq!(msgs.len(), 7);
    assert!(msgs[0].text.contains("已解封 0/6"));
    let held = st.players.core(p).unwrap().active().held().unwrap();
    assert_eq!((held.item, held.count), (id, 1));
}
