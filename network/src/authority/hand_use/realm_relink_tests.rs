//! `realm_relink` 单元测试：未解封拒绝、解封传送到位、潜行返回、冷却、目标格被堵、
//! 跨维度拒绝、乘坐载具拒绝、不消耗物品以及存档重开后返回点与冷却保留。

use super::realm_map::{altar_pos, hall_center, trial_id};
use super::realm_relink::{build_ui_payload, execute, plan_use, RelinkHost, ITEM_KEY};
use super::realm_relink_save::COOLDOWN_MS;
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::fishing::Used;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_items::{ItemId, ItemRegistry, RecipeRegistry};
use mw_packs::quests::{default_layers, Book, Command};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{SaveError, StateStore};
use mw_session::PlayerId;
use mw_wire::PlayerMove;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, NameTable};
use mw_worldgen::dimension::DimensionId;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Default)]
struct MemStore(BTreeMap<String, Vec<u8>>);

impl StateStore for MemStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}

fn hall_chunks(block_hall1_feet: bool) -> BTreeMap<ChunkPos, Chunk> {
    let mut chunks = BTreeMap::new();
    let mut spawn_chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            spawn_chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    chunks.insert(ChunkPos::new(0, 0, 0), spawn_chunk);
    let [hx, _, hz] = hall_center(1);
    let [ax, ay, az] = altar_pos(1);
    let floor_pos = BlockPos::new(hx, 24, hz);
    let mut floor_chunk = Chunk::default();
    floor_chunk.set(floor_pos.local(), BlockId(1));
    let altar = BlockPos::new(ax, ay, az);
    assert_eq!(altar.chunk(), floor_pos.chunk());
    floor_chunk.set(altar.local(), BlockId(2));
    if block_hall1_feet {
        floor_chunk.set(BlockPos::new(hx, 25, hz).local(), BlockId(1));
    }
    chunks.insert(floor_pos.chunk(), floor_chunk);
    chunks
}

fn setup(
    block_hall1_feet: bool,
) -> (
    tempfile::TempDir,
    AuthorityState,
    PlayerId,
    [u8; 32],
    ItemId,
) {
    let dir = tempfile::tempdir().unwrap();
    let names = NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:realm_gate_core".into(),
    ]);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        names.clone(),
        hall_chunks(block_hall1_feet),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        Arc::new(NameTable::from_names(vec![])),
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    st.storage.save_dir = dir.path().to_path_buf();
    let layers = default_layers(|_| true).unwrap();
    let (book, errors) = Book::build(&layers);
    assert!(errors.is_empty(), "{errors:?}");
    st.set_quest_book_for_test(book);
    let reg = ItemRegistry::from_json(
        r#"{"items":[{"key":"plot_door_relink","name":"门路重连器","category":"other"}]}"#,
    )
    .unwrap();
    st.players = Players::new(Arc::new(reg), Arc::new(RecipeRegistry::default()));
    let p = PlayerId(7);
    let ticket = [9u8; 32];
    st.server.spawn = Some([2, 0, 2]);
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    let [hx, _, hz] = hall_center(1);
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            BlockPos::new(hx, 25, hz).chunk(),
        )
        .unwrap();
    let scope = crate::dimension::DimScope::main();
    let joined = st
        .update_presence(&ticket, &scope, Default::default())
        .unwrap();
    st.update_presence(
        &ticket,
        &scope,
        PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        },
    )
    .unwrap();
    st.players.admit(p, None, [2.5, 1.0, 2.5], 0);
    st.ensure_player(p, &ticket, 0).unwrap();
    let id = st.players.registry().id(ITEM_KEY).unwrap();
    let stage = st
        .players
        .plan_all(
            p,
            vec![mw_mod_player::Op::Give {
                key: mw_runtime::action::ResKey::plain(ITEM_KEY.to_owned()),
                count: 1,
            }],
        )
        .unwrap();
    st.players.commit_player(p, stage, 0);
    (dir, st, p, ticket, id)
}

fn unseal_hall_1(st: &mut AuthorityState, p: PlayerId) {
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
        progress
            .execute(
                book,
                p.0,
                &Command::Submit { quest: trial_id(1) },
                |_| 64,
                1,
            )
            .unwrap();
    });
}

fn advance_ms(st: &mut AuthorityState, ms: u64) {
    st.world.advance(ms).unwrap();
}

#[test]
fn rejects_unsealed_then_teleports_cools_down_and_returns() {
    let (_dir, mut st, p, _, item_id) = setup(false);
    let start = st.player_feet(p).unwrap();

    // 未解封拒绝，不进冷却、不记出发点。
    let err = execute(&mut st, p, "go", "1").unwrap_err();
    assert!(err.contains("尚未解封"), "{err}");
    assert_eq!(st.player_feet(p), Some(start));
    assert_eq!(st.tools.relink.cooldown_left_ms(p.0, st.world.now_ms()), 0);

    // 解封第 1 厅后传送到位并保存出发点。
    unseal_hall_1(&mut st, p);
    let ui = build_ui_payload(&st, p).unwrap();
    assert!(
        ui.starts_with("realm_relink_ui:0:0:1|1|1|776|25|8|"),
        "{ui}"
    );
    let ok = execute(&mut st, p, "go", "1").unwrap();
    assert!(ok.contains("已传送至第1厅"), "{ok}");
    assert_eq!(st.player_feet(p), Some([776.5, 25.0, 8.5]));
    let held = st.players.core(p).unwrap().active().held().unwrap();
    assert_eq!((held.item, held.count), (item_id, 1));

    // 冷却 5 分钟内拒绝再次使用或返回。
    let cd = execute(&mut st, p, "return", "").unwrap_err();
    assert!(cd.contains("冷却中"), "{cd}");
    assert_eq!(st.player_feet(p), Some([776.5, 25.0, 8.5]));

    // 存盘再重开 RelinkHost：返回点与冷却都在。
    let mut store = MemStore::default();
    st.tools.relink.save(&mut store).unwrap();
    let reopened = RelinkHost::open(&mut store).unwrap();
    assert_eq!(reopened.cooldown_left_ms(p.0, 0), COOLDOWN_MS);
    st.tools.relink = reopened;

    // 推进 5 分钟后潜行右键返回出发点。
    advance_ms(&mut st, COOLDOWN_MS);
    let snap = st
        .players
        .snap_pose(p, st.player_pose(p))
        .sneaking(Some(true));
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
    let used = plan_use(&mut st, &views, p, [776, 25, 8]).unwrap();
    assert!(matches!(used, Some(Used::Quiet(_))));
    assert_eq!(st.player_feet(p), Some([2.5, 1.0, 2.5]));

    // 冷却结束后再次返回提示没有出发点。
    advance_ms(&mut st, COOLDOWN_MS);
    let none = execute(&mut st, p, "return", "").unwrap_err();
    assert!(none.contains("还没有记录出发点"), "{none}");
}

#[test]
fn rejects_blocked_target_other_dim_and_riding() {
    // 目标格被堵：不抬升、不移动、不触发冷却。
    let (_dir, mut st, p, _, _) = setup(true);
    unseal_hall_1(&mut st, p);
    let before = st.player_feet(p);
    let err = execute(&mut st, p, "go", "1").unwrap_err();
    assert!(err.contains("被方块堵住"), "{err}");
    assert_eq!(st.player_feet(p), before);
    assert_eq!(st.tools.relink.cooldown_left_ms(p.0, st.world.now_ms()), 0);

    // 跨维度拒绝。
    let (_dir2, mut st, p, _, _) = setup(false);
    unseal_hall_1(&mut st, p);
    let other = DimensionId::parse("base:cinder").unwrap();
    st.route.dims.mount(other.clone());
    st.route.dims.switch(p, other).unwrap();
    let err = execute(&mut st, p, "go", "1").unwrap_err();
    assert!(err.contains("主世界"), "{err}");

    // 乘坐载具拒绝。
    st.route.dims.switch(p, DimensionId::main()).unwrap();
    st.wildlife.set_rider(p.0, Some(999));
    let err = execute(&mut st, p, "go", "1").unwrap_err();
    assert!(err.contains("载具"), "{err}");
}
