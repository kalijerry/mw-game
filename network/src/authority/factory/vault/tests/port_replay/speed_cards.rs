//! 加速卡：装卡扣背包、每张翻一倍、崩溃重放和重开存档后还在，取出原样还回。

use super::*;
use mw_vault_host::PORT_CARD_SLOTS;

const CARD: &str = "vault_card_speed";

fn cards(st: &mut AuthorityState) -> u8 {
    let host = st.factory.as_mut().unwrap();
    match host.vault_view(IN, None).unwrap().page {
        Some(RemotePage::Port {
            import: true,
            cards,
            ..
        }) => cards,
        other => panic!("{other:?}"),
    }
}

#[test]
fn speed_cards_double_the_port_rate_and_survive_replay_and_reopen() {
    let store_dir = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();
    let revs = [([0, 0, 0], 1)].into();
    let (mut before, _, _) = build_port_server(store_dir.path(), true, 64, 0);
    before.storage.handoff = Some(HandoffLog::open(logs.path()).unwrap());
    let stage = before.players.plan_give(ME, CARD, 6).unwrap();
    before.players.commit_stage(stage, 0);
    save_checkpoint(store_dir.path(), &mut before);

    // 卡的内容平时由服务端按背包格填，这里直接给。
    let add = VaultOp::Gear(GearOp::PortCardAdd {
        slot: 0,
        card: mw_vault_host::Carried::plain(CARD),
    });
    let take = VaultOp::Gear(GearOp::PortCardsTake);
    for op in [&add, &take] {
        assert_eq!(VaultOp::decode(&op.encode()).unwrap(), *op);
    }
    assert!(
        send_at(&mut before, 1, IN, take.clone()).is_err(),
        "没卡可取"
    );
    for n in 0..PORT_CARD_SLOTS {
        send_at(&mut before, 2 + u64::from(n), IN, add.clone()).unwrap();
    }
    assert!(send_at(&mut before, 6, IN, add.clone()).is_err(), "装满了");
    assert!(send_at(&mut before, 7, TERM_POS, add.clone()).is_err());
    assert_eq!((cards(&mut before), bag(&before, CARD)), (4, 2));
    assert!(before.factory.as_mut().unwrap().vault_holds(IN));
    let log = before.storage.handoff.take();

    // 崩溃后从装卡前的存档点重放，一张不多一张不少。
    let (mut after, after_snap, _) = build_port_server(store_dir.path(), false, 0, 0);
    after.storage.handoff = log;
    // 存档点不含这个台架的背包，照样补到装卡前的样子。
    let stage = after.players.plan_give(ME, CARD, 6).unwrap();
    after.players.commit_stage(stage, 0);
    recover(&mut after, 0).unwrap();
    assert_eq!((cards(&mut after), bag(&after, CARD)), (4, 2));
    let plank = after.chests.items().id("plank").unwrap();
    let mut slots = vec![None; 27];
    slots[0] = Some(mw_items::ItemStack::new(plank, 64));
    after.chests.containers.set_slots(FROM, slots);
    let mut now = 0;
    // 四张卡：一拍就是一整组 64 件。
    run_beats(&mut after, &after_snap, &revs, &mut now, 1);
    assert_eq!(chest_count(&after.chests.containers, FROM), 0);
    assert_eq!(net_totals(&mut after).1, 64);

    save_checkpoint(store_dir.path(), &mut after);
    let (mut third, _, _) = build_port_server(store_dir.path(), false, 0, 0);
    assert_eq!(cards(&mut third), 4);
    send_at(&mut third, 8, IN, take).unwrap();
    assert_eq!((cards(&mut third), bag(&third, CARD)), (0, 4));
    assert!(!third.factory.as_mut().unwrap().vault_holds(IN));
}
