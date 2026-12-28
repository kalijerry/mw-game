//! 联机玩家死亡/重生对其他玩家的可见性同步回归测试（#3897）。
use super::*;
use crate::authority::{exec, exec_kill, AuthorityCommand, TerrainModule};
use crate::dimension::DimScope;
use mw_mod_vitals::VitalsRec;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

const ALICE_TICKET: [u8; 32] = [31; 32];
const BOB_TICKET: [u8; 32] = [32; 32];
const ALICE: PlayerId = PlayerId(1);
const BOB: PlayerId = PlayerId(2);

fn two_player_rig() -> Result<AuthorityState> {
    let origin = ChunkPos::new(0, 0, 0);
    let mut terrain = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            terrain.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
    ]));
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*names).clone(),
        [(origin, terrain)].into(),
    ));
    let world = modules.build(WorldConfig::default()).unwrap();
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.players = crate::authority::players::Players::new(Arc::new(items), Arc::new(recipes));
    for (ticket, id) in [(ALICE_TICKET, ALICE), (BOB_TICKET, BOB)] {
        st.grants.grant(hash_ticket(&ticket), id, 1, origin)?;
        let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
        st.update_presence(
            &ticket,
            &DimScope::main(),
            PlayerMove {
                lease: join.lease,
                sequence: 1,
                pose: Some(join.pose),
            },
        )?;
        st.admit_player(id, None, join.pose.feet, 0);
        let cfg = st.life.vitals.state.config().clone();
        st.life.vitals.state.insert(id.0, VitalsRec::fresh(&cfg), 0);
        st.life
            .diets
            .state
            .insert(id.0, mw_mod_diet::PlayerDiet::fresh());
        st.online.active_players.insert(id, 0);
    }
    st.players.give(BOB, "stone", 1, 0)?;
    Ok(st)
}

fn decode_push_players(rx: &mut PushReceiver) -> Result<Vec<VisiblePlayer>> {
    assert!(rx.has_changed()?);
    let (_, frame) = rx.borrow_and_update().clone();
    let bytes = frame.expect("push frame present");
    Ok(Presence::open(&bytes)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?
        .players)
}

#[test]
fn dead_player_vanishes_for_peers_and_reappears_on_respawn() -> Result<()> {
    let mut st = two_player_rig()?;
    let bob_lease = st.presence.0[&BOB].lease;
    let bob_pose = st.presence.0[&BOB].pose;
    let alice_lease = st.presence.0[&ALICE].lease;
    let alice_pose = st.presence.0[&ALICE].pose;

    // 初始双方互相可见，alice 订阅推送并拿到 bob 的手持物。
    let mut alice_rx = st.subscribe_players(ALICE_TICKET, DimScope::main())?;
    let initial = st.visible(ALICE, &ALICE_TICKET);
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].id, BOB.0);
    assert_eq!(
        st.held_news(ALICE, &initial),
        Some(vec![(BOB.0, "stone".into(), String::new())])
    );
    // 消费初始推送快照，便于后续精确断言死亡与重生各触发一次推送。
    let (_, _) = alice_rx.borrow_and_update().clone();

    // bob 执行 /kill 死亡。
    let now = st.world.now_ms();
    exec_kill::run_kill(&mut st, BOB, &BOB_TICKET, (BOB, OpId(1), now, Digest(1)))?;
    assert!(st.life.vitals.rec(BOB.0).unwrap().is_dead());

    // alice 立即从 visible 与推送流中不再看到 bob，且手持名单清空。
    let after_kill = st.visible(ALICE, &ALICE_TICKET);
    assert!(after_kill.is_empty(), "死亡玩家不应继续出现在别人视野中");
    let pushed_after_kill = decode_push_players(&mut alice_rx)?;
    assert!(pushed_after_kill.is_empty(), "死亡瞬间应主动推送移除帧");
    assert_eq!(st.held_news(ALICE, &after_kill), Some(Vec::new()));

    // 死去的 bob 仍保留租约以便重生，且仍能看到活着的 alice。
    assert!(st.joined_feet(BOB).is_some());
    assert_eq!(st.visible(BOB, &BOB_TICKET).len(), 1);

    // bob 停在死亡界面期间继续发心跳/原位姿，仍不会在 alice 的回执里重新站起来。
    let _ = st.update_presence(
        &BOB_TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: bob_lease,
            sequence: 1,
            pose: Some(bob_pose),
        },
    )?;
    let alice_reply = st.update_presence(
        &ALICE_TICKET,
        &DimScope::main(),
        PlayerMove {
            lease: alice_lease,
            sequence: 1,
            pose: Some(alice_pose),
        },
    )?;
    assert!(alice_reply.players.is_empty());

    // bob 重生后立即恢复可见，并主动推送给 alice。
    let respawn = AuthorityCommand::Respawn;
    let raw = respawn.encode()?;
    exec::execute_command(
        &mut st,
        &BOB_TICKET,
        OpId(2),
        &DimScope::main(),
        &raw,
        &respawn,
        ChunkPos::new(0, 0, 0),
    )?;
    assert!(!st.life.vitals.rec(BOB.0).unwrap().is_dead());
    let respawned_feet = st.joined_feet(BOB).unwrap();
    let after_respawn = st.visible(ALICE, &ALICE_TICKET);
    assert_eq!(after_respawn.len(), 1);
    assert_eq!(after_respawn[0].id, BOB.0);
    assert_eq!(after_respawn[0].pose.feet, respawned_feet);
    let pushed_after_respawn = decode_push_players(&mut alice_rx)?;
    assert_eq!(pushed_after_respawn.len(), 1);
    assert_eq!(pushed_after_respawn[0].id, BOB.0);
    assert_eq!(pushed_after_respawn[0].pose.feet, respawned_feet);
    Ok(())
}
