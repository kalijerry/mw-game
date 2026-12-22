//! 丢东西：主世界里丢的停在桥面上，不穿过地面；环上丢的躺在环面上跟着转，走过去捡得起来。
use super::rig::Client;
use super::{run, still, wait};
use mw_net::SessionCmd;
use mw_play::RemoteCmd;
use mw_player::{FrameInput, MoveInput};

/// 停在哪：哪座环（主世界为 `None`）和那里的坐标。
type Spot = (Option<u32>, [f32; 3]);

fn piles(c: &Client, item: u32) -> Vec<Spot> {
    let all = c.game.loose_items().filter(|d| d.item == item);
    all.map(|d| (d.space, d.pos)).collect()
}

/// 那一堆画在主世界哪里。
fn shown(c: &Client, item: u32) -> glam::Vec3 {
    let drop = c.game.loose_items().find(|d| d.item == item);
    c.game.drop_spot(drop.unwrap()).unwrap().0
}

/// 把手里的丢出去一件，等两边都看到它停稳。返回物品和停在哪。
pub(super) fn throw(pair: &mut [Client; 2]) -> (u32, Spot) {
    let item = pair[0].bag.held().unwrap().item;
    let had = pair[0].bag.inv.count(item);
    let aim = pair[0].game.throw_aim();
    let (from, count) = (0, 1);
    pair[0].session.send(SessionCmd::Throw { from, count, aim });
    run(pair, "两边都看到丢出去的", 10, still, |p| {
        p.iter().all(|c| piles(c, item.0).len() == 1)
    });
    wait(pair, 3);
    let rest = piles(&pair[0], item.0);
    wait(pair, 2);
    assert_eq!(piles(&pair[0], item.0), rest, "还没停稳");
    assert_eq!(piles(&pair[1], item.0), rest, "两边看到的不一样");
    assert_eq!(pair[0].bag.inv.count(item), had - 1, "没扣东西");
    (item.0, rest[0])
}

/// 站在环上丢一件，再走过去捡回来。
pub(super) fn throw_and_fetch(pair: &mut [Client; 2], space: u32) {
    let (item, (on, pos)) = throw(pair);
    assert_eq!(on, Some(space), "{pos:?}");
    let feet = pair[0].game.deck_pose().unwrap().feet.into();
    let gap = pair[0].game.deck_near(space, feet, pos.into()) - feet;
    assert!(gap.length() < 7.0, "丢出去 {gap}");
    // 画在转动的环上，不是停在原地。
    let start = shown(&pair[1], item);
    wait(pair, 3);
    let moved = shown(&pair[1], item).distance(start);
    assert!(moved > 2.0, "没跟着环走：{moved}");

    let ahead = |c: &mut Client| {
        for cmd in c.game.remote_pickups(16) {
            if let RemoteCmd::Pickup { drop_id } = cmd {
                c.session.send(SessionCmd::Pickup { drop_id });
            }
        }
        FrameInput {
            movement: MoveInput {
                forward: 0.4,
                ..Default::default()
            },
            ..Default::default()
        }
    };
    let kind = mw_items::ItemId(item);
    let had = pair[0].bag.inv.count(kind);
    run(pair, "走过去捡起来", 20, ahead, |p| {
        p[0].bag.inv.count(kind) == had + 1 && p.iter().all(|c| piles(c, item).is_empty())
    });
}
