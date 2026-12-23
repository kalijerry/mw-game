//! 村民：请来、走远了往回走、卖货得工分再买东西、读档还在。
use crate::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::village::{Side, VILLAGER_KIND};
use mw_play::Survival;

fn villagers(b: &Stepper) -> Vec<u64> {
    let all = b.game.actor_instances(1.0);
    let kin = all.iter().filter(|a| a.kind_name == VILLAGER_KIND);
    kin.map(|a| a.id).collect()
}

/// 拿着邀请函对地面上的 `point` 右键，返回新来的那一位。
fn invite(b: &mut Stepper, point: [f32; 3]) -> u64 {
    let before = villagers(b);
    b.aim(point);
    b.click().unwrap();
    b.beats_until("村民住下", 60, |b| {
        let new = villagers(b).into_iter().find(|id| !before.contains(id));
        new.is_some_and(|id| b.game.villager(id).is_some())
    })
    .unwrap();
    let mut now = villagers(b).into_iter();
    now.find(|id| !before.contains(id)).unwrap()
}

fn trade(b: &mut Stepper, id: u64, offer: &str) -> bool {
    let mut s = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    b.game.trade(id, offer, &mut s)
}

#[test]
fn invite_trade_and_reload() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.hold("village_invite", 2).unwrap();
    let first = invite(&mut b, [2.5, 0., -1.5]);
    let mason = invite(&mut b, [2.5, 0., 1.5]);
    let home = b.at(2, 0, 1);

    if b.items.id("produce_wheat").is_some() {
        b.hold("produce_wheat", 16).unwrap();
        assert!(trade(&mut b, first, "farmer_wheat"));
        b.until("卖掉小麦", |b| {
            b.count("produce_wheat") == 0 && b.game.coins() == 4
        })
        .unwrap();
        // 货交完了，再卖不成。
        assert!(!trade(&mut b, first, "farmer_wheat"));
    }
    // 第二位是石匠：列出的货里能卖圆石。
    b.hold("cobble", 32).unwrap();
    let rows = {
        let s = Survival {
            inv: &mut b.inv,
            items: &b.items,
            mode: b.mode,
        };
        b.game.villager_offers(mason, &s)
    };
    let sell = rows.iter().find(|r| r.offer == "mason_cobble").unwrap();
    assert!(sell.side == Side::Sell && sell.ready);
    assert!(trade(&mut b, mason, "mason_cobble"));
    b.until("卖掉圆石", |b| {
        b.count("cobble") == 0 && b.game.coins() > 4
    })
    .unwrap();
    let coins = b.game.coins();

    // 走上两分钟，村民还守在落脚点附近。
    let (hx, hz) = (home.x as f64 + 0.5, home.z as f64 + 0.5);
    for _ in 0..2_400 {
        b.beats(1).unwrap();
        let all = b.game.actor_instances(1.0);
        let a = all.iter().find(|a| a.id == mason).unwrap();
        let far = (a.pos[0] - hx).hypot(a.pos[2] - hz);
        assert!(far < 8.0, "走丢了：{:?}", a.pos);
    }

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("读档后村庄还在", |b| {
        b.game.coins() == coins
            && b.game.villager(first).is_some()
            && b.game.villager(mason).is_some()
    })
    .unwrap();
}
