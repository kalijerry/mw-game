//! 导入口和导出口在箱子与库网之间搬货；库存信号口按存量点亮信号灯。
use super::vault_kit::*;
use crate::world;
use mw_net::{GearOp, RemotePage, VaultOp};
use mw_world::BlockRegistry;

#[test]
fn ports_move_goods_between_chests_and_the_network() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let base = [-2, 0, 2];
    build(
        b,
        base,
        &[
            ([0, 0, 0], "base:vault_rack"),
            ([1, 0, 0], "base:vault_line_light"),
            ([2, 0, 0], "base:vault_line_light"),
            ([3, 0, 0], "base:vault_term"),
            ([1, 1, 0], "base:vault_port_in"),
            ([2, 1, 0], "base:vault_port_out"),
            ([1, 2, 0], "base:chest"),
            ([2, 2, 0], "base:chest"),
        ],
    );
    let (rack, term) = (b.at(-2, 0, 2), b.at(1, 0, 2));
    let (out, inbox, outbox) = (b.at(0, 1, 2), b.at(-1, 2, 2), b.at(0, 2, 2));
    insert_disk(b, rack, "vault_disk_1", 0);
    fill(b, inbox, "dirt", 10);
    b.beats(60).unwrap();
    assert_eq!(in_chest(b, inbox, "dirt"), 0);
    assert_eq!(total(b, term), 10);

    b.beats(60).unwrap();
    assert_eq!(in_chest(b, outbox, "dirt"), 0, "没指定就不送");
    let pick = GearOp::PortItem {
        item: "dirt".into(),
    };
    b.vault_op(out, VaultOp::Gear(pick)).unwrap();
    b.beats(120).unwrap();
    assert_eq!(in_chest(b, outbox, "dirt"), 10);
    assert_eq!(total(b, term), 0);
    assert!(disk(b, rack, 0).is_some());
}

#[test]
fn the_signal_port_follows_the_stock_of_the_chosen_item() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let base = [-2, 0, 2];
    build(
        b,
        base,
        &[
            ([0, 0, 0], "base:vault_rack"),
            ([1, 0, 0], "base:vault_line_light"),
            ([2, 0, 0], "base:vault_line_light"),
            ([3, 0, 0], "base:vault_term"),
            ([2, 1, 0], "base:vault_port_signal"),
            ([3, 1, 0], "base:signal_wire"),
            ([4, 1, 0], "base:signal_lamp"),
        ],
    );
    let (rack, term) = (b.at(-2, 0, 2), b.at(1, 0, 2));
    let (port, lamp) = (b.at(0, 1, 2), b.at(2, 1, 2));
    let on = b.game.registry().lookup("base:signal_lamp_on").unwrap();
    insert_disk(b, rack, "vault_disk_1", 0);
    let pick = GearOp::PortItem {
        item: "dirt".into(),
    };
    b.vault_op(port, VaultOp::Gear(pick)).unwrap();
    let watch = |b: &mut mw_net_glue::Stepper| match view(b, port).page {
        Some(RemotePage::Signal {
            item,
            target,
            level,
        }) => (item, target, level),
        other => panic!("{other:?}"),
    };
    let lit = |b: &mut mw_net_glue::Stepper| {
        b.beats(20).unwrap();
        b.sync(lamp).unwrap();
        b.game.block(lamp) == Some(on)
    };
    assert_eq!(watch(b), ("dirt".into(), 64, 0));
    assert!(!lit(b), "没货不亮");

    stock(b, term, "dirt", 32);
    assert!(lit(b));
    assert_eq!(watch(b), ("dirt".into(), 64, 7));

    take(b, term, "dirt", 32).unwrap();
    assert!(!lit(b), "取空了熄灭");

    put(b, term, "dirt", 1).unwrap();
    assert!(lit(b));
    b.set([0, 1, 2], "base:air").unwrap();
    assert!(!lit(b), "口拆掉了熄灭");
}

#[test]
fn port_lists_decide_what_moves() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let base = [-2, 0, 2];
    build(
        b,
        base,
        &[
            ([0, 0, 0], "base:vault_rack"),
            ([1, 0, 0], "base:vault_line_light"),
            ([2, 0, 0], "base:vault_line_light"),
            ([3, 0, 0], "base:vault_term"),
            ([1, 1, 0], "base:vault_port_in"),
            ([2, 1, 0], "base:vault_port_out"),
            ([1, 2, 0], "base:chest"),
            ([2, 2, 0], "base:chest"),
        ],
    );
    let (rack, term) = (b.at(-2, 0, 2), b.at(1, 0, 2));
    let (into, out) = (b.at(-1, 1, 2), b.at(0, 1, 2));
    let (inbox, outbox) = (b.at(-1, 2, 2), b.at(0, 2, 2));
    insert_disk(b, rack, "vault_disk_1", 0);
    let pick = |item: &str| VaultOp::Gear(GearOp::PortItem { item: item.into() });
    let card = |b: &mut mw_net_glue::Stepper, at, key: &str| {
        b.hold(key, 1).unwrap();
        let op = GearOp::PortCardAdd {
            slot: slot_of(b, key),
            card: Default::default(),
        };
        b.vault_op(at, VaultOp::Gear(op)).unwrap();
    };

    // 导入口装反相卡、指定泥土：泥土留在箱里，石头进库网。
    card(b, into, "vault_card_invert");
    b.vault_op(into, pick("dirt")).unwrap();
    fill(b, inbox, "dirt", 10);
    fill(b, inbox, "stone", 10);
    b.beats(120).unwrap();
    assert_eq!(in_chest(b, inbox, "dirt"), 10);
    assert_eq!(in_chest(b, inbox, "stone"), 0);
    assert_eq!(stored(b, term, "stone"), 10);
    // 去掉指定后名单空了，什么都收。
    b.vault_op(into, pick("dirt")).unwrap();
    b.beats(120).unwrap();
    assert_eq!(stored(b, term, "dirt"), 10);

    // 导出口装一张容量卡，两样一起送。
    card(b, out, "vault_card_cap");
    b.vault_op(out, pick("dirt")).unwrap();
    b.vault_op(out, pick("stone")).unwrap();
    assert!(b.vault_op(out, pick("cobble")).is_err(), "只有两格");
    b.beats(160).unwrap();
    assert_eq!(in_chest(b, outbox, "dirt"), 10);
    assert_eq!(in_chest(b, outbox, "stone"), 10);
}
