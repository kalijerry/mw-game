//! 钓鱼流程回归测试：v1 旧档收竿/咬钩兼容、背包满保留抛竿与咬钩、`pull_hooked_drop` 距离保护。

use super::loot::{plan_use, pull_hooked_drop};
use super::{Cast, Used};
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::command::AuthorityCommand;
use crate::authority::players::Players;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_actions::base::BaseViews;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_runtime::{ModuleSet, Residency, WorldConfig};
use mw_sandbox::fishing::{BobberState, Line, MAX_BOBBER_RANGE_MM, ROD_ITEM};
use mw_session::{Digest, OpId, PlayerId};
use mw_wire::PlayerMove;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn fishing_items() -> ItemRegistry {
    let items: Vec<String> = [
        ROD_ITEM,
        "raw_fish",
        "raw_salmon",
        "tropical_fish",
        "pufferfish",
        "leather",
        "bowl",
        "stick",
        "ink_sac",
        "bone",
        "tripwire_hook",
        "water_bottle",
        "inscribed_scroll",
        "bow",
        "name_tag",
        "saddle",
        "nautilus_shell",
    ]
    .into_iter()
    .map(|k| format!(r#"{{"key":"{k}","name":"{k}","category":"other","max_stack":1}}"#))
    .collect();
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, items.join(","))).unwrap()
}

fn setup() -> (tempfile::TempDir, AuthorityState, PlayerId) {
    let dir = tempfile::tempdir().unwrap();
    let names = NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:water".into(),
    ]);
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    let mut chunks = BTreeMap::new();
    chunks.insert(ChunkPos::new(0, 0, 0), chunk);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(names.clone(), chunks));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        Arc::new(NameTable::from_names(vec![])),
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    st.storage.save_dir = dir.path().to_path_buf();
    st.players = Players::new(
        Arc::new(fishing_items()),
        Arc::new(RecipeRegistry::default()),
    );
    let p = PlayerId(7);
    let ticket = [3u8; 32];
    st.server.spawn = Some([2, 1, 2]);
    st.grants
        .grant(
            crate::authority::grants::hash_ticket(&ticket),
            p,
            1,
            ChunkPos::new(0, 0, 0),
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
    st.life.vitals.admit(p.0, 0);
    st.life.diets.admit(p.0);
    st.players.give(p, ROD_ITEM, 1, 0).unwrap();
    (dir, st, p)
}

fn use_rod(st: &mut AuthorityState, p: PlayerId, pos: [i64; 3]) -> anyhow::Result<Option<Used>> {
    let snap = st.players.snap_pose(p, st.player_pose(p));
    let terrain = LocalTerrain::empty(&st.catalog.block_table);
    let drops = DropsSnap::new(None, 0);
    let chests = st.chests.snap_at(&[], 0);
    let rules = st.place_rules();
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &chests,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    plan_use(st, &views, p, pos)
}

fn finish_cmd(st: &mut AuthorityState, p: PlayerId, used: Used) {
    let cmd = AuthorityCommand::Use {
        pos: [2, 1, 2],
        face: 0,
        hand: 0,
        look: mw_world::LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let now = st.world.now_ms();
    used.finish(st, (p, OpId(1), now, Digest(0)), &cmd).unwrap();
}

#[test]
fn legacy_v1_cast_early_reel_never_hooks_origin_and_biting_catches_non_treasure() {
    let (_dir, mut st, p) = setup();
    let actor = st
        .dim
        .wildlife
        .spawn_with("base:wanderer", [0, 0, 0], Residency::Persistent)
        .unwrap();
    let early = Cast::legacy(Line { bite_at_ms: 99_999 }, false);
    assert!(early.is_legacy());
    st.tools.angling.casts.insert(p.0, early);
    let used = use_rod(&mut st, p, [2, 1, 2]).unwrap().unwrap();
    assert!(matches!(used, Used::Quiet(_)));
    assert!(st.tools.angling.casts.is_empty());
    let rec = st.dim.wildlife.actor_record(actor).unwrap();
    assert_eq!(rec.pose.vel_mm_s, [0; 3]);

    // 推进到咬钩窗口并确认 tick_fishing 后仍保持 is_legacy() 且能正常提竿得奖。
    st.tools
        .angling
        .casts
        .insert(p.0, Cast::legacy(Line { bite_at_ms: 5_000 }, false));
    st.world.advance(5_100).unwrap();
    st.tick_fishing();
    let ticked = st.tools.angling.cast_of(p.0).unwrap();
    assert_eq!(ticked.phase, BobberState::Biting);
    assert!(ticked.is_legacy());
    let used = use_rod(&mut st, p, [2, 1, 2]).unwrap().unwrap();
    assert!(matches!(used, Used::Commit(_)));
    // commit 尚未执行时抛竿仍保留。
    assert!(st.tools.angling.casts.contains_key(&p.0));
    finish_cmd(&mut st, p, used);
    assert!(!st.tools.angling.casts.contains_key(&p.0));
    let core = st.players.core(p).unwrap();
    let inv = &core.active().inv;
    let pack = &core.active().pack;
    let items_total: u32 = (0..inv.len())
        .filter_map(|i| inv.get(i))
        .chain((0..pack.len()).filter_map(|i| pack.get(i)))
        .map(|s| s.count)
        .sum();
    assert_eq!(items_total, 2, "应拿到一条非宝藏渔获/杂物");
}

#[test]
fn full_inventory_preserves_cast_and_bite_until_space_opens() {
    let (_dir, mut st, p) = setup();
    let rod_id = st.players.registry().id(ROD_ITEM).unwrap();
    let mut core = st.players.core(p).unwrap().clone();
    for slot in 0..core.active().inv.len() {
        core.active_mut()
            .inv
            .set(slot, Some(mw_items::ItemStack::new(rod_id, 1)));
    }
    for slot in 0..core.active().pack.len() {
        core.active_mut()
            .pack
            .set(slot, Some(mw_items::ItemStack::new(rod_id, 1)));
    }
    st.players.state.insert(p.0, core, 0);

    st.tools.angling.casts.insert(
        p.0,
        Cast {
            line: Line { bite_at_ms: 1_000 },
            told: true,
            water: Some(BlockPos::new(4, 1, 2)),
            bobber_mm: [4_500, 1_900, 2_500],
            vel_mm_s: [0; 3],
            phase: BobberState::Biting,
            cast_ms: 0,
            trail_seed: 7,
            open_water: true,
            lure: 0,
            luck: 0,
        },
    );
    st.world.advance(1_200).unwrap();

    // 背包满：返回 Quiet 提示且保留咬钩中的抛竿。
    let used = use_rod(&mut st, p, [2, 1, 2]).unwrap().unwrap();
    assert!(matches!(used, Used::Quiet(_)));
    assert!(st.tools.angling.casts.contains_key(&p.0));
    assert_eq!(st.tools.angling.pending_clear_cast, None);

    // 腾出一格后再提竿：成功 Commit 并在 finish 后清空抛竿。
    let mut core = st.players.core(p).unwrap().clone();
    core.active_mut().inv.set(1, None);
    st.players.state.insert(p.0, core, 0);
    let used = use_rod(&mut st, p, [2, 1, 2]).unwrap().unwrap();
    assert!(matches!(used, Used::Commit(_)));
    assert!(st.tools.angling.casts.contains_key(&p.0));
    finish_cmd(&mut st, p, used);
    assert!(!st.tools.angling.casts.contains_key(&p.0));

    // pull_hooked_drop 在超出浮漂最大距离或极值坐标时返回 false 且不 panic。
    assert!(!pull_hooked_drop(
        &mut st,
        [i64::MIN, 0, 0],
        [i64::MAX, 0, 0],
    ));
    assert!(!pull_hooked_drop(
        &mut st,
        [0, 0, 0],
        [MAX_BOBBER_RANGE_MM + 1_000, 0, 0],
    ));
}
