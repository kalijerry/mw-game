//! 联机的单品巨库：切换超量销毁，现状随查询回给客户端。

use super::*;
use crate::authority::terrain::bulk::group;

#[test]
fn a_player_turns_destroying_on_and_reads_the_state_back() {
    const CORE: [Coord; 3] = [2, 1, 0];
    let (_dir, mut st) = server();
    let block = st.catalog.block_table.id("base:vault_bulk_core").unwrap();
    st.land_bulk(&group(&[(CORE, block)])).unwrap();
    st.sync_factory().unwrap();
    let host = st.factory.as_mut().unwrap();
    let toggle = VaultOp::Gear(GearOp::BulkVoid);
    assert!(!host.vault_apply(CORE, &toggle), "没指定物品时开不了");
    let lock = VaultOp::Gear(GearOp::BulkLock {
        item: Some("plank".into()),
    });
    assert!(host.vault_apply(CORE, &lock));
    for expected in [true, false] {
        assert!(host.vault_apply(CORE, &toggle));
        let view = host.vault_view(CORE, None).unwrap();
        let back = TerminalView::decode(&view.encode()).unwrap();
        assert_eq!(back, view, "字节往返不丢");
        let page = back.page;
        let Some(RemotePage::Bulk {
            item,
            void_overflow,
            ..
        }) = page
        else {
            panic!("{page:?}");
        };
        assert_eq!((item.as_str(), void_overflow), ("plank", expected));
    }
}

#[test]
fn locking_a_bulk_vault_over_the_wire_sends_success_and_failure_receipts() {
    const CORE: [Coord; 3] = [4, 1, 3];
    let (_dir, mut st) = server();
    let block = st.catalog.block_table.id("base:vault_bulk_core").unwrap();
    st.land_bulk(&group(&[(CORE, block)])).unwrap();
    st.sync_factory().unwrap();
    let core = BlockPos::new(CORE[0], CORE[1], CORE[2]);
    let lock = |item: Option<&str>| {
        VaultOp::Gear(GearOp::BulkLock {
            item: item.map(str::to_owned),
        })
    };
    let latest_chat = |st: &AuthorityState, since: u64| {
        let batch = st.online.chat.poll_since(ME, since, 16);
        let texts: Vec<String> = batch.messages.into_iter().map(|m| m.text).collect();
        (batch.latest_seq, texts)
    };
    assert!(send_at(&mut st, 1, CORE, lock(Some("plank"))).is_ok());
    let (seq, msgs) = latest_chat(&st, 0);
    assert!(
        msgs.iter().any(|t| t.contains("巨库已指定物品")),
        "成功应有回执：{msgs:?}"
    );
    assert!(send_at(&mut st, 2, CORE, lock(None)).is_ok());
    let (seq, msgs) = latest_chat(&st, seq);
    assert!(
        msgs.iter().any(|t| t.contains("巨库已取消指定物品")),
        "取消应有回执：{msgs:?}"
    );
    assert!(send_at(&mut st, 3, CORE, lock(Some("no_such_item"))).is_err());
    let (seq, msgs) = latest_chat(&st, seq);
    assert!(
        msgs.iter().any(|t| t.contains("巨库指定物品失败")),
        "物品不存在应有失败回执：{msgs:?}"
    );
    assert!(send_at(&mut st, 4, CORE, lock(Some("plank"))).is_ok());
    let (seq, _) = latest_chat(&st, seq);
    let plank = st.players.registry().id("plank").unwrap().0;
    let host = st.factory.as_mut().unwrap();
    let mut store = host
        .vault
        .as_mut()
        .unwrap()
        .net
        .racks()
        .eject(core, 0)
        .unwrap();
    store.limits.total = 64;
    assert_eq!(store.insert(plank, 1).taken, 1);
    let _ = host
        .vault
        .as_mut()
        .unwrap()
        .net
        .racks()
        .insert(core, 0, store);
    assert!(send_at(&mut st, 5, CORE, lock(Some("stick"))).is_err());
    let (_, msgs) = latest_chat(&st, seq);
    assert!(
        msgs.iter().any(|t| t.contains("巨库指定物品失败")),
        "非空换货应有失败回执：{msgs:?}"
    );
}
