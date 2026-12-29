//! `gate_address_book` 单元测试：未装配提示、空簿提示、已登记门与链路状态摘要、不扣物品、非地址簿忽略。

use super::gate_book::{plan_use, ITEM_KEY};
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::fishing::Used;
use crate::authority::pack_wire::gates;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_items::{ItemId, ItemRegistry, RecipeRegistry};
use mw_packs::gates::{GatesModule, GatesSnapshot, GATES_ID};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state(with_gates: bool) -> AuthorityState {
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let items = Arc::new(NameTable::from_names(vec![]));
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        names.clone(),
        BTreeMap::from([(ChunkPos::new(0, 0, 0), Chunk::default())]),
    ));
    if with_gates {
        set.add(GatesModule);
    }
    let world = set
        .build(WorldConfig {
            seed: 42,
            ..Default::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        items,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let reg = ItemRegistry::from_json(
        r#"{"items":[
            {"key":"gate_address_book","name":"地址簿","category":"other"},
            {"key":"cloth","name":"布","category":"material"}
        ]}"#,
    )
    .unwrap();
    st.players = Players::new(Arc::new(reg), Arc::new(RecipeRegistry::default()));
    st
}

fn admit_with_item(
    st: &mut AuthorityState,
    dir: &std::path::Path,
    key: &str,
) -> (PlayerId, ItemId) {
    st.storage.save_dir = dir.to_path_buf();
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
    let id = st.players.registry().id(key).unwrap();
    let stage = st
        .players
        .plan_all(
            p,
            vec![mw_mod_player::Op::Give {
                key: mw_runtime::action::ResKey::plain(key.to_owned()),
                count: 1,
            }],
        )
        .unwrap();
    st.players.commit_player(p, stage, 0);
    (p, id)
}

#[test]
fn gate_book_reports_disabled_and_empty_states() {
    let mut off = test_state(false);
    let lines = gates::summary_lines(&mut off);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("未启用门网络"), "{}", lines[0]);

    let mut on = test_state(true);
    let lines = gates::summary_lines(&mut on);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("地址簿为空"), "{}", lines[0]);
}

#[test]
fn gate_book_right_click_lists_entries_and_keeps_item() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = test_state(true);
    let (p, id) = admit_with_item(&mut st, dir.path(), ITEM_KEY);
    let add = gates::run(&mut st, p, "gate 3 deep", true).unwrap();
    let addr = add.message.strip_prefix("ok: ").unwrap().to_owned();
    assert_eq!(addr.len(), 8, "{}", add.message);
    gates::run(&mut st, p, "supply 9000 40 50", true).unwrap();
    // 未知 8 位全零地址不能误解析为序号 0，拒绝且不扣能量。
    let err = gates::run(&mut st, p, "dial 00000000 2", true).unwrap_err();
    assert!(err.to_string().contains("未知门地址"), "{err}");
    assert_eq!(
        st.world
            .snapshot_of::<GatesSnapshot>(GATES_ID)
            .unwrap()
            .1
            .energy,
        9000
    );
    gates::run(&mut st, p, &format!("dial {addr} 2"), true).unwrap();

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
    assert_eq!(msgs.len(), 2);
    assert!(msgs[0].text.contains("已登记 1 座门"), "{}", msgs[0].text);
    assert!(msgs[0].text.contains("拨号中"), "{}", msgs[0].text);
    assert!(msgs[0].text.contains("能量 5000"), "{}", msgs[0].text);
    assert!(msgs[1].text.contains("deep"), "{}", msgs[1].text);
    assert!(msgs[1].text.contains(&addr), "{}", msgs[1].text);
    assert!(msgs[1].text.contains("门槛 3"), "{}", msgs[1].text);

    // 链路占用时再次拨号拒绝且不扣能量。
    let busy = gates::run(&mut st, p, &format!("dial {addr} 2"), true).unwrap_err();
    assert!(busy.to_string().contains("链路已占用"), "{busy}");
    assert_eq!(
        st.world
            .snapshot_of::<GatesSnapshot>(GATES_ID)
            .unwrap()
            .1
            .energy,
        5000
    );

    let held = st.players.core(p).unwrap().active().held().unwrap();
    assert_eq!((held.item, held.count), (id, 1));

    st.world.advance(5000).unwrap();
    let open = st
        .world
        .snapshot_of::<GatesSnapshot>(GATES_ID)
        .unwrap()
        .1
        .clone();
    assert_eq!(
        open.link.map(|(_, ph)| ph),
        Some(mw_packs::gates::LinkPhase::Open)
    );
    assert_eq!(open.ends.in_transit, 20);
    st.world.advance(1000).unwrap();
    gates::run(&mut st, p, "close", true).unwrap();
    let closed = st.world.snapshot_of::<GatesSnapshot>(GATES_ID).unwrap().1;
    assert_eq!(closed.ends.receiver_stock, 20);
    assert_eq!(closed.ends.sender_stock, 20);
    assert_eq!(closed.ends.in_transit, 0);
}

#[test]
fn gate_book_ignores_other_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = test_state(true);
    let (p, _) = admit_with_item(&mut st, dir.path(), "cloth");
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
    assert!(plan_use(&mut st, &views, p, [0, 64, 0]).unwrap().is_none());
}
