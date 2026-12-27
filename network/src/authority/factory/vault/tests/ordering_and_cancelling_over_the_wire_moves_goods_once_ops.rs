//! 从 `tests` 拆出：`ordering_and_cancelling_over_the_wire_moves_goods_once`、`replaying_a_logged_order_runs_it_once_and_aligns_the_revision`、`bag` 等。

use super::*;

#[test]
fn ordering_and_cancelling_over_the_wire_moves_goods_once() {
    let (_dir, mut st) = server();
    assert!(send(&mut st, 1, sticks(1000)).is_err(), "缺料不能开工");
    assert_eq!(planks(&mut st), 8);
    assert_eq!(st.factory.as_ref().unwrap().vault_rev(), 0);
    assert_eq!(send(&mut st, 2, sticks(4)).unwrap().revision, 1);
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    assert_eq!(view.orders.len(), 1);
    assert_eq!(view.orders[0].item, "stick");
    assert!(planks(&mut st) < 8, "开工时扣料");
    let id = view.orders[0].id;
    assert!(send(&mut st, 3, VaultOp::OrderCancel { id: id + 1 }).is_err());
    send(&mut st, 4, VaultOp::OrderCancel { id }).unwrap();
}

#[test]
fn replaying_a_logged_order_runs_it_once_and_aligns_the_revision() {
    let (_dir, mut st) = server();
    let part = st.vault_part(TERM, &sticks(4)).unwrap();
    assert_eq!((part.pre, part.post), (0, 1));
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), 0);
    redo(&mut st, &part.name, &part.stage, part.post).unwrap();
    assert_eq!(current_rev(&mut st, &part.name).unwrap(), 1);
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    assert_eq!(view.orders.len(), 1);
    // 做不成的记录只对齐修订，不拒绝开服。
    let bad = st.vault_part(TERM, &sticks(1000)).unwrap();
    redo(&mut st, &bad.name, &bad.stage, bad.post).unwrap();
    assert_eq!(current_rev(&mut st, &bad.name).unwrap(), 2);
}

pub(super) fn bag(st: &AuthorityState, item: &str) -> u32 {
    let id = st.players.registry().id(item).unwrap();
    let core = st.players.core(ME).unwrap();
    core.inv(mw_mod_player::Mode::Survival).inv.count(id)
}

#[test]
fn taking_and_storing_over_the_wire_moves_goods_between_bag_and_network() {
    let (_dir, mut st) = server();
    let take = |qty| VaultOp::Take {
        item: "plank".into(),
        qty,
    };
    assert!(send(&mut st, 1, take(9)).is_err(), "网络里只有 8 个");
    assert_eq!(planks(&mut st), 8);
    send(&mut st, 2, take(5)).unwrap();
    assert_eq!((planks(&mut st), bag(&st, "plank")), (3, 5));
    let put = |item: &str, qty| VaultOp::Put {
        slot: 0,
        item: item.into(),
        qty,
    };
    assert!(
        send(&mut st, 3, put("stick", 1)).is_err(),
        "格里不是这种物品"
    );
    assert!(
        send(&mut st, 4, put("plank", 6)).is_err(),
        "背包里只有 5 个"
    );
    assert_eq!(planks(&mut st), 3);
    send(&mut st, 5, put("plank", 2)).unwrap();
    assert_eq!((planks(&mut st), bag(&st, "plank")), (5, 3));
    assert_eq!(st.factory.as_ref().unwrap().vault_rev(), 2);
}

#[test]
fn ordering_something_already_in_stock_still_makes_new_ones() {
    let (_dir, mut st) = server();
    let stage = st.players.plan_give(ME, "stick", 16).unwrap();
    st.players.commit_stage(stage, 0);
    let put = VaultOp::Put {
        slot: 0,
        item: "stick".into(),
        qty: 16,
    };
    send(&mut st, 1, put).unwrap();
    send(&mut st, 2, sticks(4)).unwrap();
    assert!(planks(&mut st) < 8, "库里有木棍也要扣料现做");
}
