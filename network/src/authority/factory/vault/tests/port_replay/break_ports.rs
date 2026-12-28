//! 装了加速卡的口随时能拆：挖和扳手都行，卡跟着掉在地上，一张不多一张不少，崩溃重放一致。

use super::*;
use crate::authority::command::LOOK_NONE;
use crate::authority::exec::execute_command;
use crate::authority::grants::hash_ticket;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_vault_host::tools::WRENCH;

const KEY: [u8; 32] = [42; 32];

fn act(st: &mut AuthorityState, op: u64, cmd: AuthorityCommand) -> anyhow::Result<CommandReceipt> {
    let scope = st.route.dims.current(ME);
    let bytes = cmd.encode()?;
    execute_command(st, &KEY, OpId(op), &scope, &bytes, &cmd, cmd.chunk_pos())
}

fn dig(pos: [Coord; 3]) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: 0,
    }
}

fn right_click(pos: [Coord; 3]) -> AuthorityCommand {
    AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    }
}

fn start(dir: &std::path::Path, logs: &std::path::Path, fresh: bool) -> AuthorityState {
    let (mut st, _, _) = build_port_server(dir, fresh, 0, 0);
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    // 存档点不含这个台架的背包，两次都照样发一遍。
    for (item, n) in [(WRENCH, 1), ("vault_card_speed", 6)] {
        let stage = st.players.plan_give(ME, item, n).unwrap();
        st.players.commit_stage(stage, 0);
    }
    st.storage.handoff = Some(HandoffLog::open(logs).unwrap());
    st
}

/// 地上某样东西的总数。
fn ground(st: &AuthorityState, item: &str) -> u32 {
    let (_, snap) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap();
    let named = |i: u32| st.catalog.items.names().get(i as usize);
    snap.drops
        .iter()
        .filter(|d| named(d.item).is_some_and(|n| n.trim_start_matches("base:") == item))
        .map(|d| d.count)
        .sum()
}

fn left(st: &mut AuthorityState, pos: [Coord; 3]) -> u8 {
    st.factory.as_ref().unwrap().vault_cards(pos).len() as u8
}

fn check(st: &mut AuthorityState) {
    st.sync_factory().unwrap();
    assert_eq!((left(st, IN), left(st, OUT)), (0, 0));
    assert_eq!(ground(st, "vault_card_speed"), 4);
    assert_eq!(ground(st, "vault_port_in"), 1);
    assert_eq!(ground(st, "vault_port_out"), 1);
    assert_eq!(bag(st, "vault_card_speed"), 2);
}

#[test]
fn ports_with_cards_break_by_digging_or_wrench_and_give_the_cards_back() {
    let store_dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let mut st = start(store_dir.path(), logs.path(), true);
    save_checkpoint(store_dir.path(), &mut st);

    let slot = 1;
    let add = VaultOp::Gear(GearOp::PortCardAdd {
        slot,
        card: mw_vault_host::Carried::plain("vault_card_speed"),
    });
    for (n, pos) in [(1, IN), (2, IN), (3, IN), (4, OUT)] {
        send_at(&mut st, n, pos, add.clone()).unwrap();
    }
    assert_eq!((left(&mut st, IN), left(&mut st, OUT)), (3, 1));

    let receipt = act(&mut st, 5, dig(IN)).unwrap();
    assert_eq!(act(&mut st, 5, dig(IN)).unwrap(), receipt, "重试不再掉一份");
    assert_eq!(ground(&st, "vault_card_speed"), 3);
    // 库网扳手右键整个拆下。
    act(&mut st, 6, right_click(OUT)).unwrap();
    // 盘架里有盘：扳手和挖掘一样拦下。
    assert!(act(&mut st, 7, right_click(RACK)).is_err());
    assert!(act(&mut st, 8, dig(RACK)).is_err());
    check(&mut st);
    let log = st.storage.handoff.take();
    drop(st);

    let mut back = start(store_dir.path(), logs.path(), false);
    back.storage.handoff = log;
    recover(&mut back, 0).unwrap();
    check(&mut back);
}

#[test]
fn the_wrench_goes_by_the_sneak_carried_on_the_click_not_the_pose() {
    let store_dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let (mut st, _, _) = build_port_server(store_dir.path(), true, 0, 0);
    st.grants
        .grant(hash_ticket(&KEY), ME, 1, ChunkPos::new(0, 0, 0))
        .unwrap();
    let stage = st.players.plan_give(ME, "wrench", 1).unwrap();
    st.players.commit_stage(stage, 0);
    st.storage.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    // 这个台架没有任何位姿上报，潜不潜行只能看命令。
    assert!(act(&mut st, 1, right_click(IN)).is_err(), "没潜行不拆");
    let sneaking = AuthorityCommand::Use {
        pos: IN,
        face: 2,
        hand: mw_world::HAND_SNEAK,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    act(&mut st, 2, sneaking).unwrap();
    assert_eq!(ground(&st, "vault_port_in"), 1);
}
