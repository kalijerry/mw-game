//! 便携折叠储物箱液体格解包放置、占用拒绝与满包破坏封存回归测试。

use mw_items::{ItemStack, PORTABLE_BOX_SLOTS};
use mw_sandbox::storage_blocks::PORTABLE_BOX;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockRegistry, Chunk, ChunkPos, LocalPos, AIR};

use super::tests::test_state;
use super::{block_id_at, res_key};
use crate::authority::block_table::reference;
use crate::authority::command::{AuthorityCommand, CommandReceipt, LOOK_NONE};
use crate::authority::recovery::NOT_EXECUTED;
use crate::authority::state::AuthorityState;

fn give_packed_box(st: &mut AuthorityState, p: PlayerId, item: &str, count: u32) -> ItemStack {
    let items = st.players.reg.clone();
    let mut slots = vec![None; PORTABLE_BOX_SLOTS];
    slots[0] = Some(ItemStack::new(items.id(item).unwrap(), count));
    let packed = mw_mod_containers::portable::pack_box_item(&items, PORTABLE_BOX, &slots).unwrap();
    let stage = st
        .players
        .plan(
            p,
            mw_mod_player::Op::Give {
                key: res_key(&items, packed),
                count: 1,
            },
            None,
        )
        .unwrap();
    st.players.commit_player(p, stage, 0);
    packed
}

fn run_sealed_act(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    p: PlayerId,
    op: u64,
    cmd: &AuthorityCommand,
) -> (anyhow::Result<CommandReceipt>, OpId, Digest) {
    let op_id = OpId(op);
    let digest = mw_session::digest(&op.to_le_bytes());
    if st.online.sessions.phase(p) != mw_session::Phase::Active {
        st.online.sessions.force_close(p);
        st.online.sessions.secure_verified(p);
        st.online.sessions.authenticated(p, 1).unwrap();
    }
    let _ = st.online.sessions.submit(p, op_id, digest).unwrap();
    let res =
        crate::authority::exec_act::run_act(st, ticket, (p, op_id, digest), (cmd, false, None), op);
    (res, op_id, digest)
}

#[test]
fn portable_box_liquid_place_occupied_refuse_and_full_break_seal_not_executed() {
    // 便携箱与绑定箱必须登记在活塞方块之后，不偏移既有方块编号。
    let reg = reference().unwrap();
    let piston_id = reg.lookup("base:piston").unwrap();
    let pbox_ref = reg.lookup(PORTABLE_BOX).unwrap();
    assert!(piston_id.0 < pbox_ref.0);

    let mut st = test_state();
    let items = st.players.reg.clone();
    let water = st.catalog.block_table.id("base:water").unwrap();
    let stone = st.catalog.block_table.id("base:stone").unwrap();
    let pbox_id = st.catalog.block_table.id(PORTABLE_BOX).unwrap();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(LocalPos::new(1, 0, 1), water);
    chunk.set(LocalPos::new(2, 0, 2), stone);
    let cpos = ChunkPos::new(0, 4, 0);
    st.install_with_limit(cpos, chunk, 64, &[]).unwrap();

    let p1 = PlayerId(10);
    let ticket = [7u8; 32];
    st.grants
        .grant(crate::authority::grants::hash_ticket(&ticket), p1, 1, cpos)
        .unwrap();
    st.online.sessions.secure_verified(p1);
    st.online.sessions.authenticated(p1, 1).unwrap();
    st.players.admit(p1, None, [0.5, 64.0, 0.5], 0);

    // 1. 液体格（base:water）直接解包放置，禁止回退成空 27 格容器。
    let _ = give_packed_box(&mut st, p1, "iron_ingot", 12);
    let use_water = AuthorityCommand::Use {
        pos: [1, 63, 1],
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let (res, _, _) = run_sealed_act(&mut st, &ticket, p1, 1, &use_water);
    assert!(res.is_ok(), "液体格放置便携箱应解包成功: {res:?}");
    assert_eq!(block_id_at(&st, [1, 64, 1]), Some(pbox_id));
    let water_box = st.chests.containers.get([1, 64, 1]).unwrap();
    assert!(water_box.is_portable());
    assert_eq!(
        water_box.slots()[0],
        Some(ItemStack::new(items.id("iron_ingot").unwrap(), 12))
    );

    // 2. 已占用实心格明确拒绝并经 run_act 封存 NOT_EXECUTED，手持带载荷箱不受损。
    let packed2 = give_packed_box(&mut st, p1, "iron_ingot", 5);
    let use_solid = AuthorityCommand::Use {
        pos: [2, 63, 2],
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    let (res2, op2, digest2) = run_sealed_act(&mut st, &ticket, p1, 2, &use_solid);
    assert!(res2.is_err());
    assert!(st
        .online
        .sessions
        .operations()
        .receipt(p1, op2, digest2)
        .is_some_and(|r| r.to_bytes().starts_with(NOT_EXECUTED)));
    assert_eq!(block_id_at(&st, [2, 64, 2]), Some(stone));
    assert_eq!(
        st.players.core(p1).unwrap().active().inv.get(0),
        Some(packed2)
    );

    // 3. 满包破坏便携箱被拒时必须封存 NOT_EXECUTED，箱体与箱内物资完好无损。
    for _ in 0..36 {
        let _ = st.players.give(p1, "stone", 64, 0);
    }
    let break_water_box = AuthorityCommand::Break {
        pos: [1, 64, 1],
        face: 2,
        expect_chunk_rev: 0,
    };
    let (res3, op3, digest3) = run_sealed_act(&mut st, &ticket, p1, 3, &break_water_box);
    assert!(res3.is_err());
    assert!(st
        .online
        .sessions
        .operations()
        .receipt(p1, op3, digest3)
        .is_some_and(|r| r.to_bytes().starts_with(NOT_EXECUTED)));
    assert_eq!(block_id_at(&st, [1, 64, 1]), Some(pbox_id));
    assert_eq!(
        st.chests.containers.get([1, 64, 1]).unwrap().slots()[0],
        Some(ItemStack::new(items.id("iron_ingot").unwrap(), 12))
    );
}
