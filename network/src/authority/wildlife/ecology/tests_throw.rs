//! 投掷雪球/鸡蛋安全性回归测试：仅命中纯底座生态实体、跨保护区不击退且不孵化。

use super::throw::{apply_throw, egg_should_hatch, trace_throw, ThrownKind};
use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::DropsSnap;
use crate::authority::claims;
use crate::authority::grants::{hash_ticket, AuthorityGrants};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainModule, TerrainSnapshot, TERRAIN_ID};
use mw_actions::base::BaseViews;
use mw_runtime::{resolve_packs, MemoryStore, ModuleSet, Residency, WorldConfig, ENGINE_VERSION};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos, NameTable};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

fn test_state_with_claims() -> AuthorityState {
    let names = NameTable::from_names(vec!["base:air".into(), "base:stone".into()]);
    let items = Arc::new(NameTable::from_names(vec![]));
    let chunk = ChunkPos::new(0, 0, 0);
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new(
        names.clone(),
        BTreeMap::from([(chunk, Chunk::default())]),
    ));
    let world = set.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        Arc::new(names),
        items,
        Arc::new(RwLock::new(BTreeMap::new())),
        BTreeMap::new(),
    );
    let plan = resolve_packs(ENGINE_VERSION, &[mw_mod_claims::MANIFEST]).unwrap();
    st.packs.claims = claims::open(&plan, &mut MemoryStore::default()).unwrap();
    let mut grants = AuthorityGrants::new();
    grants
        .grant(hash_ticket(&[1; 32]), PlayerId(1), 1, chunk)
        .unwrap();
    grants
        .grant(hash_ticket(&[2; 32]), PlayerId(2), 1, chunk)
        .unwrap();
    st.grants = grants;
    st.dim.wildlife.load(chunk);
    st
}

#[test]
fn throw_ignores_non_ecology_actors_in_path_and_apply() {
    let mut st = test_state_with_claims();
    // 在射线前方放置非生态实体（游走者），后方放置纯底座生态绵羊。
    let non_eco = st
        .dim
        .wildlife
        .spawn_with("base:wanderer", [2_000, 1_000, 0], Residency::Persistent)
        .unwrap();
    let sheep = st
        .dim
        .wildlife
        .spawn_with(
            "base:meadow_sheep",
            [5_000, 1_000, 0],
            Residency::Persistent,
        )
        .unwrap();
    let vel_before = st.dim.wildlife.actor_record(non_eco).unwrap().pose.vel_mm_s;

    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
    let terrain = LocalTerrain::gather(
        snap,
        &st.catalog.block_table,
        &st.chunk_revs,
        [0; 3],
        [0; 3],
    );
    let p_snap = st.players.snap(PlayerId(1), Some([0.0, 0.0, 0.0]));
    let boxes = st.chests.snap_at(&[], st.world.now_ms());
    let drops = DropsSnap::new(None, 0);
    let rules = st.place_rules();
    let views = BaseViews {
        player: &p_snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    let (_, hit) = trace_throw(&st, &views, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
    assert_eq!(
        hit,
        Some(sheep),
        "trace_throw 应跳过非生态实体并命中生态绵羊"
    );

    // 即使直接调用 apply_throw 也不得击退或标记非生态实体受击。
    apply_throw(
        &mut st,
        PlayerId(1),
        ThrownKind::Snowball,
        [2, 1, 0],
        Some(non_eco),
        [1.0, 0.0, 0.0],
    );
    assert_eq!(
        st.dim.wildlife.actor_record(non_eco).unwrap().pose.vel_mm_s,
        vel_before
    );
    assert_eq!(st.dim.wildlife.encode_hurt_seqs_for_test(non_eco), 0);
}

#[test]
fn throw_respects_claims_for_knockback_and_egg_hatch() {
    let mut st = test_state_with_claims();
    // 玩家 1 认领区块 (0, 0)。
    claims::run(&mut st, PlayerId(1), "team alpha").unwrap();
    claims::run(&mut st, PlayerId(1), "claim 0 0").unwrap();
    assert!(st.claims_allow_edit(PlayerId(1), [2, 1, 2]));
    assert!(!st.claims_allow_edit(PlayerId(2), [2, 1, 2]));

    let sheep = st
        .dim
        .wildlife
        .spawn_with(
            "base:meadow_sheep",
            [2_500, 1_000, 2_500],
            Residency::Persistent,
        )
        .unwrap();
    let vel_before = st.dim.wildlife.actor_record(sheep).unwrap().pose.vel_mm_s;

    // 玩家 2 向他人保护区内投掷雪球：不得击退或标记受击。
    apply_throw(
        &mut st,
        PlayerId(2),
        ThrownKind::Snowball,
        [2, 1, 2],
        Some(sheep),
        [1.0, 0.0, 0.0],
    );
    assert_eq!(
        st.dim.wildlife.actor_record(sheep).unwrap().pose.vel_mm_s,
        vel_before
    );
    assert_eq!(st.dim.wildlife.encode_hurt_seqs_for_test(sheep), 0);

    // 玩家 2 向他人保护区内投掷鸡蛋：不得孵化出常驻幼鸡，也不推进 throw_counter。
    let seed = st.server.world_info.0 as u64;
    let impact = [2, 1, 2];
    for _ in 0..32 {
        apply_throw(
            &mut st,
            PlayerId(2),
            ThrownKind::Egg,
            impact,
            None,
            [1.0, 0.0, 0.0],
        );
    }
    let fowls_after_outsider = st
        .dim
        .wildlife
        .active_actors_all()
        .into_iter()
        .filter(|(_, k, _)| k == "base:farm_fowl")
        .count();
    assert_eq!(fowls_after_outsider, 0);
    assert_eq!(st.dim.wildlife.ecology().throw_counter, 0);

    // 玩家 1 在自己领地内按命中孵化序号投掷鸡蛋：正常孵化出幼鸡。
    let hatch_seq = (0..64u64)
        .find(|&seq| egg_should_hatch(seed, 1, seq, impact))
        .expect("应存在可孵化序号");
    st.dim.wildlife.ecology_mut().throw_counter = hatch_seq;
    apply_throw(
        &mut st,
        PlayerId(1),
        ThrownKind::Egg,
        impact,
        None,
        [1.0, 0.0, 0.0],
    );
    let fowls_after_owner = st
        .dim
        .wildlife
        .active_actors_all()
        .into_iter()
        .filter(|(_, k, _)| k == "base:farm_fowl")
        .count();
    assert_eq!(fowls_after_owner, 1);
}
