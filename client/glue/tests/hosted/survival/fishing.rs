//! 抛竿、咬钩、提竿：客户端只发右键，鱼由服务端给。
use crate::{view, world, World};
use mw_net_glue::Stepper;

/// 脚边两格外挖一格水，手持鱼竿对着它。
fn at_the_pool(b: &mut Stepper) {
    b.set([2, -1, 0], "base:water").unwrap();
    b.hold("fishing_rod", 1).unwrap();
    b.aim([2.5, -0.2, 0.5]);
}

fn bitten(b: &Stepper) -> bool {
    b.net.told.iter().any(|t| t.contains("有鱼咬钩"))
}

#[test]
fn a_cast_survives_a_reopen_and_reels_in_a_fish() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(7);
    at_the_pool(&mut b);
    b.click().unwrap();
    b.beats(2).unwrap();
    assert!(!bitten(&b), "刚抛出去不会立刻咬钩");
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("鱼竿回到背包", |b| b.count("fishing_rod") == 1)
        .unwrap();
    b.frame(Default::default());
    b.aim([2.5, -0.2, 0.5]);
    b.beats_until("鱼咬钩", 800, |b| bitten(b)).unwrap();
    b.click().unwrap();
    b.beats_until("钓上一条鱼", 40, |b| b.count("raw_fish") == 1)
        .unwrap();
}
