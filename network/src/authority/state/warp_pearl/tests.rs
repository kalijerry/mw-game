//! 权威端跃迁珍珠冷却、库存扣除、静滞舱加载票、碰撞预备传送与冰船高速防回拉测试。

use crate::authority::state::AuthorityState;
use crate::authority::{hash_ticket, PlayerMove, TerrainModule};
use crate::dimension::DimScope;
use anyhow::Result;
use mw_mod_vitals::VitalsRec;
use mw_player::mobility::WARP_PEARL_ITEM_KEY;
use mw_player::pearl::PEARL_COOLDOWN_MS;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::PlayerId;
use mw_transport::BOAT_KIND;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

const TICKET: [u8; 32] = [77; 32];
const ME: PlayerId = PlayerId(1);

fn build_rig(
    extra_names: &[&str],
    setup: impl FnOnce(&mut std::collections::BTreeMap<ChunkPos, Chunk>),
) -> Result<AuthorityState> {
    let mut names_vec = vec!["base:air".to_owned(), "base:stone".to_owned()];
    for &n in extra_names {
        names_vec.push(n.to_owned());
    }
    let names = Arc::new(NameTable::from_names(names_vec));
    let mut chunks = std::collections::BTreeMap::new();
    let mut c0 = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            c0.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    chunks.insert(ChunkPos::new(0, 0, 0), c0);
    setup(&mut chunks);
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks));
    let mut st = AuthorityState::for_test(
        modules.build(WorldConfig::default()).unwrap(),
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.server.spawn = Some([2, 1, 2]);
    st.grants
        .grant(hash_ticket(&TICKET), ME, 1, ChunkPos::new(0, 0, 0))?;
    st.players.admit(ME, None, [2.5, 1.0, 2.5], 0);
    let scope = DimScope::main();
    let joined = st.update_presence(&TICKET, &scope, Default::default())?;
    st.update_presence(
        &TICKET,
        &scope,
        PlayerMove {
            lease: joined.lease,
            sequence: 1,
            pose: Some(joined.pose),
        },
    )?;
    let cfg = st.life.vitals.state.config().clone();
    st.life.vitals.state.insert(ME.0, VitalsRec::fresh(&cfg), 0);
    Ok(st)
}

fn give_pearls(st: &mut AuthorityState, count: u32) {
    st.players.give(ME, WARP_PEARL_ITEM_KEY, count, 0).unwrap();
}

#[test]
fn throw_consumes_pearl_enforces_cooldown_and_teleports_on_hit() -> Result<()> {
    let mut st = build_rig(&[], |chunks| {
        let mut wall = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                wall.set(LocalPos::new(x, 0, z), BlockId(1));
            }
        }
        for y in 1..=8 {
            for z in 0..16 {
                wall.set(LocalPos::new(0, y, z), BlockId(1));
            }
        }
        chunks.insert(ChunkPos::new(1, 0, 0), wall);
    })?;
    st.grants
        .grant(hash_ticket(&TICKET), ME, 1, ChunkPos::new(1, 0, 0))?;
    give_pearls(&mut st, 2);
    let pid = st.throw_warp_pearl(ME, [2.5, 3.0, 2.5], [1.0, 0.25, 0.0])?;
    assert!(st
        .throw_warp_pearl(ME, [2.5, 3.0, 2.5], [1.0, 0.0, 0.0])
        .is_err());
    assert!(st.warp_pearls.ticket_of(pid).is_some());
    assert_eq!(st.warp_pearls.active_count(), 1);

    for _ in 0..40 {
        st.world.step().unwrap();
        st.step_warp_pearls()?;
        if st.warp_pearls.active_count() == 0 {
            break;
        }
    }
    assert_eq!(st.warp_pearls.active_count(), 0);
    let feet = st.player_feet(ME).unwrap();
    assert!(feet[0] > 14.0 && feet[0] < 17.0, "应传送至墙前: {feet:?}");
    let ready = st.warp_pearls.ready_at_ms(ME);
    assert!(ready >= PEARL_COOLDOWN_MS);
    Ok(())
}

#[test]
fn stasis_pearl_keeps_ticket_until_remote_recall() -> Result<()> {
    let mut st = build_rig(&["base:bubble_column_up"], |chunks| {
        let c0 = chunks.get_mut(&ChunkPos::new(0, 0, 0)).unwrap();
        for y in 1..=4 {
            c0.set(LocalPos::new(6, y, 2), BlockId(2));
        }
    })?;
    give_pearls(&mut st, 1);
    let pid = st.throw_warp_pearl(ME, [6.5, 5.2, 2.5], [0.0, -1.0, 0.0])?;
    for _ in 0..20 {
        st.world.step().unwrap();
        st.step_warp_pearls()?;
    }
    assert!(st.warp_pearls.is_stasis(pid));
    let tid = st.warp_pearls.ticket_of(pid).expect("静滞态应维持加载票");
    assert!(st.load_tickets.get(tid).is_some());

    let recalled = st.recall_stasis_pearls_at(mw_world::BlockPos::new(6, 5, 2))?;
    assert_eq!(recalled, 1);
    assert_eq!(st.warp_pearls.active_count(), 0);
    let feet = st.player_feet(ME).unwrap();
    assert!((feet[0] - 6.5).abs() < 0.6 && feet[1] >= 4.0, "{feet:?}");
    Ok(())
}

#[test]
fn boat_ice_cap_raises_limit_only_on_ice_surfaces() -> Result<()> {
    let mut st = build_rig(&["base:pack_ice", "base:blue_ice"], |chunks| {
        let c0 = chunks.get_mut(&ChunkPos::new(0, 0, 0)).unwrap();
        c0.set(LocalPos::new(4, 0, 2), BlockId(2));
        c0.set(LocalPos::new(8, 0, 2), BlockId(3));
    })?;
    let ride_at = |s: &mut AuthorityState, x_mm: i64| {
        let b = s
            .wildlife
            .spawn_vehicle(BOAT_KIND, [x_mm, 1_000, 2_500], 0)
            .unwrap();
        s.wildlife.set_rider(ME.0, Some(b));
    };
    ride_at(&mut st, 2_500);
    assert_eq!(st.boat_ice_cap(ME), None);
    ride_at(&mut st, 4_500);
    assert_eq!(st.boat_ice_cap(ME), Some(46.0));
    ride_at(&mut st, 8_500);
    assert_eq!(st.boat_ice_cap(ME), Some(80.0));
    Ok(())
}

#[test]
fn throw_intent_runs_through_authority_and_enforces_cooldown() -> Result<()> {
    let mut st = build_rig(&[], |chunks| {
        let mut wall = Chunk::default();
        for x in 0..16 {
            for z in 0..16 {
                wall.set(LocalPos::new(x, 0, z), BlockId(1));
            }
        }
        for y in 1..=8 {
            for z in 0..16 {
                wall.set(LocalPos::new(0, y, z), BlockId(1));
            }
        }
        chunks.insert(ChunkPos::new(1, 0, 0), wall);
    })?;
    st.grants
        .grant(hash_ticket(&TICKET), ME, 1, ChunkPos::new(1, 0, 0))?;
    give_pearls(&mut st, 2);
    let scope = DimScope::main();
    let cmd = crate::authority::command::AuthorityCommand::Intent {
        system: "mobility".into(),
        verb: "throw_warp_pearl".into(),
        arg: "1000,250,0".into(),
    };
    let receipt = crate::authority::exec::execute_command(
        &mut st,
        &TICKET,
        mw_session::OpId(1),
        &scope,
        b"pearl-1",
        &cmd,
        ChunkPos::new(0, 0, 0),
    )?;
    assert_eq!(receipt.revision, 1);
    assert_eq!(st.warp_pearls.active_count(), 1);
    // 冷却期内的第二次投掷被拒绝，不会再扣除珍珠。
    assert!(crate::authority::exec::execute_command(
        &mut st,
        &TICKET,
        mw_session::OpId(2),
        &scope,
        b"pearl-2",
        &cmd,
        ChunkPos::new(0, 0, 0),
    )
    .is_err());
    assert_eq!(st.warp_pearls.active_count(), 1);
    // 非法方向（零向量）同样拒绝。
    let bad = crate::authority::command::AuthorityCommand::Intent {
        system: "mobility".into(),
        verb: "throw_warp_pearl".into(),
        arg: "0,0,0".into(),
    };
    assert!(crate::authority::exec::execute_command(
        &mut st,
        &TICKET,
        mw_session::OpId(3),
        &scope,
        b"pearl-3",
        &bad,
        ChunkPos::new(0, 0, 0),
    )
    .is_err());
    for _ in 0..40 {
        st.world.step().unwrap();
        st.step_warp_pearls()?;
        if st.warp_pearls.active_count() == 0 {
            break;
        }
    }
    let feet = st.player_feet(ME).unwrap();
    assert!(feet[0] > 14.0 && feet[0] < 17.0, "应传送至墙前: {feet:?}");
    Ok(())
}

#[test]
fn water_over_soul_sand_column_holds_pearl_in_stasis() -> Result<()> {
    let mut st = build_rig(&["base:soul_sand", "base:water"], |chunks| {
        let c0 = chunks.get_mut(&ChunkPos::new(0, 0, 0)).unwrap();
        c0.set(LocalPos::new(6, 0, 2), BlockId(2));
        for y in 1..=4 {
            c0.set(LocalPos::new(6, y, 2), BlockId(3));
        }
    })?;
    give_pearls(&mut st, 1);
    let pid = st.throw_warp_pearl(ME, [6.5, 5.2, 2.5], [0.0, -1.0, 0.0])?;
    for _ in 0..20 {
        st.world.step().unwrap();
        st.step_warp_pearls()?;
    }
    assert!(
        st.warp_pearls.is_stasis(pid),
        "魂沙上的水源气泡柱应让跃迁珍珠进入静滞态"
    );
    let recalled = st.recall_stasis_pearls_at(mw_world::BlockPos::new(6, 5, 2))?;
    assert_eq!(recalled, 1);
    assert_eq!(st.warp_pearls.active_count(), 0);
    Ok(())
}
