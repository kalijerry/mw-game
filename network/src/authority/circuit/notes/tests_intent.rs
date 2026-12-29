//! 音符盒意图拒绝封存与防幻影条目回归测试。

use super::tests::{build_names, host_with_names, place};
use super::{run_intent, SYSTEM};
use crate::authority::command::AuthorityCommand;
use crate::authority::recovery::NOT_EXECUTED;
use crate::authority::state::AuthorityState;
use crate::dimension::DimScope;
use mw_sandbox::signal_names::NOTE_BLOCK;
use mw_session::{Admit, Digest, OpId, Phase, PlayerId};
use mw_world::ChunkPos;

fn auth(st: &mut AuthorityState, player: PlayerId, now: u64) {
    if matches!(st.online.sessions.phase(player), Phase::Suspended { .. }) {
        st.online.sessions.resume(player, 1, 0, now, 0).unwrap();
    } else {
        st.online.sessions.secure_verified(player);
        let _ = st.online.sessions.authenticated(player, 1);
    }
}

fn submit_op(st: &mut AuthorityState, player: PlayerId, op: OpId, digest: Digest, now: u64) {
    auth(st, player, now);
    assert_eq!(
        st.online.sessions.submit(player, op, digest),
        Ok(Admit::New)
    );
}

fn check_sealed(st: &mut AuthorityState, player: PlayerId, op: OpId, digest: Digest, now: u64) {
    auth(st, player, now);
    match st.online.sessions.submit(player, op, digest) {
        Ok(Admit::Replay(receipt)) => assert!(receipt.head().starts_with(NOT_EXECUTED)),
        other => panic!("拒绝回执须被封存为 NOT_EXECUTED，实际为 {other:?}"),
    }
}

#[test]
fn tune_rejects_non_note_blocks_and_run_intent_seals_refusals() {
    let names = build_names();
    let mut st = host_with_names(names.clone());
    let (air, stone, nb, unloaded) = ([3, 5, 3], [4, 5, 3], [5, 5, 3], [900, 5, 900]);
    place(&mut st, &names, &[(stone, "base:stone"), (nb, NOTE_BLOCK)]);

    assert!(st.tune_note_block(air).is_none());
    assert!(st.tune_note_block(stone).is_none());
    assert!(st.tune_note_block(unloaded).is_none());
    assert!(
        st.dim.circuit.notes.bank_is_empty(),
        "非音符盒或未加载格不得写入幻影音高条目"
    );

    let player = PlayerId(9);
    let ticket = [44u8; 32];
    st.grants
        .grant(
            crate::authority::hash_ticket(&ticket),
            player,
            1,
            ChunkPos::new(0, 0, 0),
        )
        .unwrap();
    st.players.admit(player, None, [4.5, 5.0, 4.5], 0);
    st.update_presence(&ticket, &DimScope::main(), mw_wire::PlayerMove::default())
        .unwrap();
    assert!(st.place_player(player, [4.5, 5.0, 4.5]));

    // 1. 对石头发送 tune：返回 Rejected 并封存拒绝回执，不写 NoteBank。
    let (op1, d1) = (OpId(1), Digest(1));
    let cmd1 = AuthorityCommand::Intent {
        system: SYSTEM.into(),
        verb: "tune".into(),
        arg: "4,5,3".into(),
    };
    submit_op(&mut st, player, op1, d1, 100);
    let err = run_intent(&mut st, &ticket, (player, op1, d1), &cmd1, 100).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<crate::RequestError>(),
        Some(crate::RequestError::Rejected)
    ));
    check_sealed(&mut st, player, op1, d1, 101);
    assert!(st.dim.circuit.notes.bank_is_empty());

    // 2. 未知动作与超距同样返回 Rejected 并封存。
    for (op, d, verb, arg, now) in [
        (OpId(2), Digest(2), "bogus", "5,5,3", 102),
        (OpId(3), Digest(3), "tune", "900,5,900", 104),
    ] {
        let cmd = AuthorityCommand::Intent {
            system: SYSTEM.into(),
            verb: verb.into(),
            arg: arg.into(),
        };
        submit_op(&mut st, player, op, d, now);
        let err = run_intent(&mut st, &ticket, (player, op, d), &cmd, now).unwrap_err();
        assert!(matches!(
            err.downcast_ref::<crate::RequestError>(),
            Some(crate::RequestError::Rejected)
        ));
        check_sealed(&mut st, player, op, d, now + 1);
    }

    // 3. 对真实音符盒发送 tune 成功并推进音高。
    let (op4, d4) = (OpId(4), Digest(4));
    let cmd4 = AuthorityCommand::Intent {
        system: SYSTEM.into(),
        verb: "tune".into(),
        arg: "5,5,3".into(),
    };
    submit_op(&mut st, player, op4, d4, 106);
    assert!(run_intent(&mut st, &ticket, (player, op4, d4), &cmd4, 106).is_ok());
    assert_eq!(st.dim.circuit.notes.pitch(nb).value(), 1);
}
