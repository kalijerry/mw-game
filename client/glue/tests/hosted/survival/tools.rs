//! 工具：挖掘快慢、采集门槛、耐久损耗。
use crate::{creative, world, World};
use mw_items::{Inventory, ItemStack};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::AIR;

/// 要挖的那一格：脚边地面。
const AT: [i32; 3] = [1, -1, 0];

/// 木镐挖得动、但等级不够不掉落：只磨工具。
const NO_DROP: &str = "base:ore_iron";

/// 把目标格换成 `block`，瞄准后一直挖到空，返回按住左键的帧数。
fn mine(b: &mut Stepper, block: &str) -> usize {
    b.set(AT, block).unwrap();
    // 松手几帧，清掉上一块的进度和冷却。
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([1.5, -0.02, 0.5]);
    let at = b.at(AT[0], AT[1], AT[2]);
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
    b.beats(5).unwrap();
    frames
}

/// 背包里和地上的物品总数。
fn owned(b: &Stepper) -> u32 {
    let carried = b.inv.inv.slots().iter().chain(b.inv.pack.slots());
    let held: u32 = carried.flatten().map(|s| s.count).sum();
    held + b.game.loose_items().map(|d| d.count).sum::<u32>()
}

#[test]
fn pickaxe_tiers_speed_up_mining_monotonically() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let mut frames = Vec::new();
    for pick in ["wooden_pick", "copper_pick", "iron_pick"] {
        b.hold(pick, 1).unwrap();
        frames.push(mine(b, "base:stone"));
    }
    assert!(
        frames[0] > frames[1] && frames[1] > frames[2],
        "预期木镐 > 铜镐 > 铁镐用时，实际 {frames:?}"
    );
}

#[test]
fn stone_and_ores_enforce_harvest_tier_for_drops() {
    let mut w = world(2026);
    let b = &mut w.bench;
    // 先徒手，背包还是空的。
    let cases = [
        ("base:stone", None, false),
        ("base:ore_coal", None, false),
        ("base:stone", Some("wooden_pick"), true),
        ("base:ore_coal", Some("wooden_pick"), true),
        ("base:ore_iron", Some("wooden_pick"), false),
        ("base:ore_iron", Some("copper_pick"), true),
        ("base:ore_nickel", Some("copper_pick"), false),
        ("base:ore_nickel", Some("iron_pick"), true),
    ];
    for (block, tool, drops) in cases {
        if let Some(tool) = tool {
            b.hold(tool, 1).unwrap();
        }
        let before = owned(b);
        mine(b, block);
        if drops {
            b.beats_until("掉落", 40, |b| owned(b) > before).unwrap();
        } else {
            b.beats(20).unwrap();
            assert_eq!(owned(b), before, "{tool:?} 挖 {block} 不应掉落");
        }
    }
}

#[test]
fn creative_breaks_a_high_tier_ore_without_drops() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    assert_eq!(mine(b, "base:ore_nickel"), 1, "创造模式一帧挖开高阶矿石");
    b.beats(20).unwrap();
    assert_eq!(owned(b), 0);
}

#[test]
fn survival_wears_the_tool_keeps_the_wear_across_reopen_and_wears_it_out() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let pick = b.items.id("wooden_pick").unwrap();
    let max = b.items.get(pick).tool.unwrap().max_durability;
    b.hold("wooden_pick", 1).unwrap();
    let wear = |b: &Stepper| b.inv.held().and_then(|s| b.items.tool_durability(s));
    assert_eq!(wear(&b), Some((max, max)));

    mine(&mut b, NO_DROP);
    b.until("耐久减一", |b| wear(b) == Some((max - 1, max)))
        .unwrap();
    // 磨损工具不与全新工具合并。
    let worn = b.inv.held().unwrap();
    let fresh = ItemStack::new(pick, 1);
    let mut bag = Inventory::new(2);
    assert!(bag.insert(&b.items, fresh).is_none());
    assert!(bag.insert(&b.items, worn).is_none());
    assert_eq!((bag.get(0), bag.get(1)), (Some(fresh), Some(worn)));

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, crate::view()).unwrap();
    b.until("损耗还在", |b| wear(b) == Some((max - 1, max)))
        .unwrap();

    // 挖到只剩一点，再挖一块工具就没了。
    for _ in 0..max - 2 {
        mine(&mut b, NO_DROP);
    }
    b.until("只剩一点", |b| wear(b) == Some((1, max))).unwrap();
    let name = b.items.get(pick).name.clone();
    let broken = format!("{name} 已损坏");
    assert!(!b.notices.contains(&broken), "还没坏就提示了");
    mine(&mut b, NO_DROP);
    b.until("工具没了", |b| b.inv.held().is_none()).unwrap();
    assert!(b.notices.contains(&broken), "{:?}", b.notices);
}

#[test]
fn creative_mining_does_not_wear_the_tool() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    b.hold("wooden_pick", 1).unwrap();
    let pick = b.items.id("wooden_pick").unwrap();
    let max = b.items.get(pick).tool.unwrap().max_durability;
    mine(b, "base:stone");
    b.beats(20).unwrap();
    let held = b.inv.held().unwrap();
    assert_eq!(b.items.tool_durability(held), Some((max, max)));
    assert_eq!(held.data, None);
    assert!(b.notices.is_empty(), "{:?}", b.notices);
}
