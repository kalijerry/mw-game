//! 丢东西：主世界里丢的停在桥面上，不穿过地面，两个人看到同一处。
use super::rig::Client;
use super::{run, still, wait};
use mw_net::SessionCmd;

fn piles(c: &Client, item: u32) -> Vec<[f32; 3]> {
    let all = c.game.loose_items().filter(|d| d.item == item);
    all.map(|d| d.pos).collect()
}

/// 把手里的丢出去一件，等两边都看到它停稳。返回物品和停在哪。
pub(super) fn throw(pair: &mut [Client; 2]) -> (u32, [f32; 3]) {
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
