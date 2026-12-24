//! 站在转动的大环上丢东西：从手边出去，落在环上跟着走。
use super::clicks_ring::{go, stay};
use crate::{creative, world, World};
use mw_net_glue::Stepper;
use mw_play::Survival;

/// 丢出去的那件离玩家眼睛多远，还没看到时为 `None`。
fn apart(b: &Stepper) -> Option<f64> {
    let id = b.items.id("dirt").unwrap().0;
    let me = b.game.player().camera().eye;
    let mut found = b.game.loose_items().filter(|d| d.item == id);
    let at = found.next()?.pos;
    assert!(found.next().is_none(), "只丢了一件");
    Some(me.distance(at.into()))
}

#[test]
fn a_thrown_item_leaves_the_hand_and_stays_on_the_ring() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.hold("dirt", 4).unwrap();
    b.net.server_command("/ring".into());
    go(&mut b);
    let from = b.game.player().body.pos;
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    assert!(b.game.throw_held(&mut s, false), "丢得出去");
    let first = (0..20).find_map(|_| {
        stay(&mut b, 1);
        apart(&b)
    });
    assert!(first.expect("看到丢出的东西") < 4.0, "{first:?}");
    // 落稳以后每一拍都在脚边不远，不会因为服务端隔一阵才报一次位置就来回跳。
    stay(&mut b, 15);
    let rest = apart(&b).expect("还在环上");
    for _ in 0..25 {
        stay(&mut b, 1);
        let now = apart(&b).expect("还在环上");
        assert!((now - rest).abs() < 1.0, "离眼睛从 {rest} 跳到 {now}");
    }
    let moved = b.game.player().body.pos.distance(from);
    assert!(moved > 50.0, "环在转：{moved}");
}

/// 拆环时散落在环上的东西掉到外面，不跟着环消失。
#[test]
fn clearing_the_ring_drops_what_lies_on_it() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.hold("dirt", 4).unwrap();
    b.net.server_command("/ring".into());
    go(&mut b);
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    assert!(b.game.throw_held(&mut s, false), "丢得出去");
    stay(&mut b, 15);
    assert!(apart(&b).is_some());
    b.net.server_command("/ring clear".into());
    // 人和东西一起直直往下掉，所以还在身边。
    stay(&mut b, 10);
    assert!(b.game.deck_pose().is_none(), "环没了");
    let off = apart(&b).expect("东西还在");
    assert!(off < 20.0, "离人 {off}");
}
