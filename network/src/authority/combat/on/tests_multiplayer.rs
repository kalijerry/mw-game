//! 多人同场并发击杀战利品守恒、掉线离线基地保护与复活庇护边界测试。

use super::ground::flag_table;
use super::step::advance;
use super::tests_knockback::make_authority;
use super::*;
use crate::authority::command::AuthorityCommand;
use crate::authority::grants::hash_ticket;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainSnapshot;
use crate::authority::wildlife::Wildlife;
use mw_mod_combat::host::{BASE_MOB_HP, BONE_ITEM, MOB_KINDS, MOB_SPEC, MOB_WANDERER_KIND};
use mw_mod_player::PlayerRead;
use mw_runtime::{MemoryStore, Residency};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos};
use std::collections::BTreeSet;

fn count_item(st: &AuthorityState, player: PlayerId, key: &str) -> u32 {
    let snap = st.players.snap(player, st.player_feet(player));
    let Some(core) = snap.core(player.0) else {
        return 0;
    };
    let Some(id) = snap.registry().id(key) else {
        return 0;
    };
    (0..core.active().inv.slots().len())
        .filter_map(|i| core.active().inv.get(i))
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum()
}

#[test]
fn two_players_striking_same_mob_yield_exactly_one_kill_and_no_double_loot() {
    use std::sync::Arc;
    let (mut st, p1, t1, mob, _) = make_authority();
    // 装入含骨头物品的真实物品表，验证击杀战利品直接入包且总量守恒。
    let mut catalog = mw_items::Catalog::default();
    catalog
        .append(mw_mod_combat::host::COMBAT_ITEMS_JSON, r#"{"recipes":[]}"#)
        .unwrap();
    let (items, recipes) = catalog.build().unwrap();
    st.players = crate::authority::players::Players::new(Arc::new(items), Arc::new(recipes));
    let p2 = PlayerId(99);
    let t2 = [2u8; 32];
    st.grants
        .grant(hash_ticket(&t2), p2, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(p1, None, [2.0, 5.0, 2.0], 0);
    st.ensure_player(p1, &t1, 0).unwrap();
    st.players.admit(p2, None, [2.0, 5.0, 2.0], 0);
    st.ensure_player(p2, &t2, 0).unwrap();

    // 把敌怪血量调到一击必倒（空手伤害 1），两名玩家几乎同时挥击。
    st.dim.combat.as_mut().unwrap().host.hurt(
        0,
        mob,
        &st.dim.wildlife.actor_record(mob).unwrap().pose,
        BASE_MOB_HP - 1,
    );

    let cmd = AuthorityCommand::Attack {
        actor_id: mob,
        seen: None,
        at_ms: 0,
    };
    let first = super::attack::run(&mut st, &t1, (p1, OpId(1), 0, Digest(0)), &cmd);
    let second = super::attack::run(&mut st, &t2, (p2, OpId(2), 0, Digest(0)), &cmd);
    assert!(first.is_ok(), "首位击杀者应成功：{first:?}");
    assert!(second.is_err(), "次位攻击者应被拒绝，不能重复击杀");
    assert_eq!(
        count_item(&st, p1, BONE_ITEM) + count_item(&st, p2, BONE_ITEM),
        1,
        "两人同时击杀同一只普通敌怪，骨头总数必须守恒为 1"
    );
    assert_eq!(st.combat.as_ref().unwrap().host.view().kills, 1);
}

#[test]
fn offline_base_does_not_spawn_mobs_or_start_involuntary_waves() {
    let names: Vec<String> = ["base:air", "base:dirt"].map(String::from).into();
    let loaded = BTreeSet::from([ChunkPos::new(0, 0, 0)]);
    let mut wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        19,
        0,
        &loaded,
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    let mut combat = CombatServer {
        host: CombatHost::new(19),
        trail: Default::default(),
        last_ms: 0,
        hits: VecDeque::new(),
        flags: flag_table(&names).unwrap(),
        hulls: crate::authority::block_table::WalkDefs::hulls(&names)
            .unwrap()
            .into(),
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: super::sites::SiteScan::new(&names),
        owners: Default::default(),
        told: Vec::new(),
    };
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 4, z), BlockId(1));
        }
    }
    let mut snap = TerrainSnapshot::default();
    snap.chunks.insert(ChunkPos::new(0, 0, 0), chunk);

    // 玩家掉线（在线列表为空）：推进 120 秒也不刷怪、不产生命中、不触发试炼。
    for t in (1_000..=120_000).step_by(1_000) {
        advance(&mut combat, &mut wildlife, &snap, 15, &[], t);
    }
    assert!(wildlife.active_of_any(&MOB_KINDS).is_empty());
    assert!(combat.take_hits().is_empty());
    assert_eq!(combat.host.view().spawn_counter, 0);
    assert!(!combat.host.view().trial.is_active());
}

#[test]
fn revived_player_gets_shelter_without_disturbing_distant_player_combat() {
    let names: Vec<String> = ["base:air", "base:dirt"].map(String::from).into();
    let loaded = BTreeSet::from([ChunkPos::new(0, 0, 0), ChunkPos::new(10, 0, 0)]);
    let mut wildlife = Wildlife::open_with(
        &mut MemoryStore::default(),
        23,
        0,
        &loaded,
        Default::default(),
        &MOB_KINDS.map(|k| (k, MOB_SPEC)),
    )
    .unwrap();
    let mut combat = CombatServer {
        host: CombatHost::new(23),
        trail: Default::default(),
        last_ms: 0,
        hits: VecDeque::new(),
        flags: flag_table(&names).unwrap(),
        hulls: crate::authority::block_table::WalkDefs::hulls(&names)
            .unwrap()
            .into(),
        weather: WeatherRegistry::new(),
        passive: BTreeSet::new(),
        sites: super::sites::SiteScan::new(&names),
        owners: Default::default(),
        told: Vec::new(),
    };
    let mut snap = TerrainSnapshot::default();
    for cx in [0, 10] {
        let mut chunk = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(LocalPos::new(x, 4, z), BlockId(1));
            }
        }
        snap.chunks.insert(ChunkPos::new(cx, 0, 0), chunk);
    }
    let p_rev = PlayerId(1);
    let p_far = PlayerId(2);
    let near_mob = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [3_500, 5_000, 2_500],
            Residency::Persistent,
        )
        .unwrap();
    let far_mob = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [162_500, 5_000, 2_500],
            Residency::Persistent,
        )
        .unwrap();
    combat.host.player_struck(0, p_rev.0);
    combat.host.player_struck(0, p_far.0);

    combat.player_revived(1_000, p_rev, [1.5, 5.0, 2.5], &mut wildlife);
    assert!(
        wildlife.actor_record(near_mob).is_none(),
        "复活点旁的怪被清掉"
    );
    assert!(wildlife.actor_record(far_mob).is_some(), "远处玩家的怪保留");

    // 庇护期内远处玩家正常受击，而刚复活的玩家旁的新怪不会锁定他。
    let p_rev_mob = wildlife
        .spawn_with(
            MOB_WANDERER_KIND,
            [3_000, 5_000, 2_500],
            Residency::Persistent,
        )
        .unwrap();
    advance(
        &mut combat,
        &mut wildlife,
        &snap,
        15,
        &[(p_rev, [1.5, 5.0, 2.5]), (p_far, [161.5, 5.0, 2.5])],
        2_000,
    );
    let hits = combat.take_hits();
    assert!(
        hits.iter().all(|h| h.player != p_rev),
        "庇护期内不应打刚复活的玩家"
    );
    assert!(
        hits.iter().any(|h| h.player == p_far && h.mob == far_mob),
        "远处玩家的战斗不受影响"
    );
    assert!(wildlife.actor_record(p_rev_mob).is_some());
}

#[test]
fn spectator_is_ignored_by_regular_hostile_mob_step_combat() {
    use mw_mod_player::Mode;

    let (mut st, p_spec, t_spec, mob, _) = make_authority();
    st.players.admit(p_spec, None, [2.0, 5.0, 2.0], 0);
    st.ensure_player(p_spec, &t_spec, 0).unwrap();
    if let Some(core) = st.players.state.core(p_spec.0).cloned() {
        let mut spec = core;
        spec.mode = Mode::Spectator;
        st.players.state.insert(p_spec.0, spec, 1);
    }
    st.stand_for_test(p_spec, [2.0, 5.0, 2.0]);

    let p_surv = PlayerId(99);
    let t_surv = [99u8; 32];
    st.grants
        .grant(hash_ticket(&t_surv), p_surv, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    st.players.admit(p_surv, None, [2.5, 5.0, 2.0], 0);
    st.ensure_player(p_surv, &t_surv, 0).unwrap();
    st.stand_for_test(p_surv, [2.5, 5.0, 2.0]);
    st.combat.as_mut().unwrap().host.player_struck(0, p_surv.0);
    st.dim.wildlife.pack_set_pose(
        mob,
        mw_runtime::ActorPose {
            pos_mm: [2_200, 5_000, 2_000],
            ..st.dim.wildlife.actor_record(mob).unwrap().pose
        },
    );

    let targetable = st.online_targetable_feet();
    assert!(targetable.iter().all(|(id, _)| *id != p_spec));
    assert!(targetable.iter().any(|(id, _)| *id == p_surv));

    for _ in 0..30 {
        st.world.step().unwrap();
        st.step_combat().unwrap();
    }
    let hits = st.take_mob_hits();
    assert!(hits.iter().all(|h| h.player != p_spec));
    assert!(hits.iter().any(|h| h.player == p_surv));
}
