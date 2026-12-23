//! 贪婪与过热诅咒在服务端挖掘时生效（#3715）。过热的期望值按说明：连挖满八块后再挖烫一点。
use crate::world;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::AIR;

/// 换上带 `ench` 的铁镐。
fn pick(b: &mut Stepper, ench: &str) {
    let item = b.items.id("iron_pick").unwrap();
    b.command(format!("/give iron_pick 1 {ench}"), |b| {
        b.count("iron_pick") >= 1
    })
    .unwrap();
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .unwrap();
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

/// 挖脚边东侧的 `block`，挖完只走 `rest` 拍。
fn mine(b: &mut Stepper, block: &str, rest: usize) {
    b.set([1, -1, 0], block).unwrap();
    for _ in 0..3 {
        b.frame(FrameInput::default());
    }
    b.aim([1.5, -0.02, 0.5]);
    let at = b.at(1, -1, 0);
    let mut frames = 0;
    while b.game.block(at) != Some(AIR) {
        assert!(frames < 2000, "挖不开 {block}");
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        frames += 1;
    }
    b.settle().unwrap();
    b.beats(rest).unwrap();
}

#[test]
fn greed_curse_yields_extra_ore() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "curse_greed:1");
    for _ in 0..8 {
        b.set([1, -1, 0], "base:air").unwrap();
        mine(b, "base:ore_coal", 20);
    }
    let coal = b.items.id("coal").unwrap();
    let loose = b.game.loose_items().filter(|d| d.item == coal.0);
    let got = b.count("coal") + loose.map(|d| d.count).sum::<u32>();
    assert!(got > 8, "八块矿只出了 {got} 份");
}

#[test]
fn overheat_curse_burns_after_eight_quick_blocks() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "curse_overheat:1");
    let full = b.game.vitals_view().health;
    for _ in 0..8 {
        mine(b, "base:stone", 1);
    }
    assert_eq!(b.game.vitals_view().health, full, "八块以内不烫手");
    mine(b, "base:stone", 1);
    b.beats_until("烫伤", 40, |b| b.game.vitals_view().health == full - 1)
        .unwrap();
}
