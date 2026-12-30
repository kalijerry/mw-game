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

#[test]
fn gate_writes_do_not_conflict_with_player_terrain_ops_and_record_passages() {
    use mw_runtime::{MemoryStore, RawCmd};

    let noop_terrain = |st: &mut AuthorityState, p: PlayerId| {
        let rev = st
            .world
            .revision(crate::authority::terrain::TERRAIN_ID)
            .unwrap();
        st.world
            .submit(RawCmd {
                target: crate::authority::terrain::TERRAIN_ID.into(),
                player: p.0,
                op: 1,
                expected_revision: rev,
                payload: b"place 0 1 0 base:stone".to_vec(),
            })
            .unwrap();
    };

    // 先写地形（player, op=1），再执行 /gate add 不应触发 CommandLog 冲突。
    let mut st = test_state(true);
    let p = PlayerId(7);
    noop_terrain(&mut st, p);
    let added = gates::run(&mut st, p, "gate 3 alpha", true).unwrap();
    let alpha = added.message.strip_prefix("ok: ").unwrap().to_owned();
    assert_eq!(alpha.len(), 8);

    // 反向顺序：先执行 /gate add，再由同一玩家写地形（player, op=1）同样不冲突。
    let mut st2 = test_state(true);
    let added2 = gates::run(&mut st2, p, "gate 3 beta", true).unwrap();
    let beta = added2.message.strip_prefix("ok: ").unwrap().to_owned();
    noop_terrain(&mut st2, p);

    // pass 经独立写者提交后，passages 仍应记录真实玩家编号，且读档后条目保留。
    gates::run(&mut st2, p, "supply 9000 20 20", true).unwrap();
    gates::run(&mut st2, p, &format!("dial {beta} 1"), true).unwrap();
    st2.world.advance(5000).unwrap();
    gates::run(&mut st2, p, "pass 3", true).unwrap();
    let snap = st2.world.snapshot_of::<GatesSnapshot>(GATES_ID).unwrap().1;
    assert!(snap.passages.contains_key(&p.0), "{:?}", snap.passages);
    assert!(!snap
        .passages
        .contains_key(&crate::authority::writers::GATES));
    for _ in 0..3 {
        if st2.world.awaited_events() == 0 {
            break;
        }
        st2.world.step().unwrap();
    }
    let mut store = MemoryStore::default();
    st2.world.save_at_boundary(&mut store).unwrap();
    let mut reopened = test_state(true);
    reopened.world.load(&mut store).unwrap();
    let rs = reopened
        .world
        .snapshot_of::<GatesSnapshot>(GATES_ID)
        .unwrap()
        .1;
    assert_eq!(rs.entries.len(), 1);
    assert_eq!(rs.entries[0].1, "beta");
    assert!(rs.passages.contains_key(&p.0));
}
