//! 工具铭刻在服务端挖掘时生效：掉落与耐久（#3715）。期望值按铭刻说明算。
use crate::world;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::AIR;

/// 脚边一圈可挖的地面格。
const CELLS: [[i32; 2]; 8] = [
    [1, 0],
    [1, 1],
    [1, -1],
    [0, 1],
    [0, -1],
    [-1, 0],
    [-1, 1],
    [-1, -1],
];

/// 摆一块 `block` 在脚边第 `i` 格，挖掉并等掉落进包。
fn mine(b: &mut Stepper, i: usize, block: &str) {
    dig(b, i, block);
    b.beats(20).unwrap();
}

/// 同上，但挖完服务端不再走拍，拾取延迟过不去。
fn dig(b: &mut Stepper, i: usize, block: &str) {
    let [x, z] = CELLS[i % CELLS.len()];
    b.set([x, -1, z], block).unwrap();
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([x as f32 + 0.5, -0.02, z as f32 + 0.5]);
    let at = b.at(x, -1, z);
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
}

/// 背包里和地上的 `key` 总数。
fn total(b: &Stepper, key: &str) -> u32 {
    let item = b.items.id(key).expect(key);
    let loose = b.game.loose_items().filter(|d| d.item == item.0);
    b.count(key) + loose.map(|d| d.count).sum::<u32>()
}

/// 背包里的物品总件数。
fn carried(b: &Stepper) -> u32 {
    let slots = b.inv.inv.slots().iter().chain(b.inv.pack.slots());
    slots.flatten().map(|s| s.count).sum()
}

/// 拿一把带 `ench` 的铁镐。
fn pick(b: &mut Stepper, ench: &str) {
    let item = b.items.id("iron_pick").unwrap();
    b.command(format!("/give iron_pick 1 {ench}"), |b| {
        b.count("iron_pick") == 1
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

fn wear(b: &Stepper) -> u32 {
    let item = b.items.id("iron_pick").unwrap();
    let mut slots = b.inv.inv.slots().iter().flatten();
    let stack = slots.find(|s| s.item == item).expect("镐还在");
    b.items.tool_wear(*stack)
}

#[test]
fn silk_shape_keeps_the_block() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "silk_shape:1");
    mine(b, 0, "base:glass");
    // 掉落列表比回执晚一步，等它到。
    b.beats_until("掉落到账", 100, |b| total(b, "glass") > 0)
        .unwrap();
    assert_eq!(total(b, "glass"), 1, "玻璃原样收回");
}

#[test]
fn auto_smelt_yields_the_ingot() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "auto_smelt:1");
    mine(b, 0, "base:ore_iron");
    // 掉落列表比回执晚一步，等它到。
    b.beats_until("掉落到账", 100, |b| total(b, "iron_ingot") > 0)
        .unwrap();
    assert_eq!(total(b, "iron_ingot"), 1);
}

#[test]
fn fortune_yields_more_from_ores() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "fortune_ore:3");
    for i in 0..CELLS.len() {
        mine(b, i, "base:ore_coal");
    }
    let got = total(b, "coal");
    assert!(got > CELLS.len() as u32, "八块矿只出了 {got} 份");
}

#[test]
fn unbreaking_saves_durability() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "unbreaking:3");
    for i in 0..CELLS.len() {
        mine(b, i, "base:stone");
    }
    assert!(wear(b) < CELLS.len() as u32, "耐久 {}", wear(b));
}

#[test]
fn dig_mend_restores_one_point_every_eighth_block() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "dig_mend:1");
    for i in 0..CELLS.len() {
        mine(b, i, "base:stone");
    }
    assert_eq!(wear(b), 7);
}

#[test]
fn magnet_pull_picks_up_from_farther_away() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "magnet_pull:2");
    // 四格外那块石头掉在原地，平常的拾取距离够不着。
    b.set([4, -1, 0], "base:stone").unwrap();
    for _ in 0..10 {
        b.frame(FrameInput::default());
    }
    b.aim([4.5, 0.0, 0.5]);
    let at = b.at(4, -1, 0);
    let mut frames = 0;
    while b.game.block(at) != Some(AIR) {
        assert!(frames < 2000, "挖不开");
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        frames += 1;
    }
    b.settle().unwrap();
    b.beats_until("吸进包里", 100, |b| carried(b) == 2).unwrap();
}

#[test]
fn molten_magnet_puts_the_ingot_straight_into_the_pack() {
    let mut w = world(2026);
    let b = &mut w.bench;
    pick(b, "auto_smelt:1 magnet_pull:1");
    dig(b, 0, "base:ore_iron");
    // 只走六拍（300 毫秒），掉在地上的话还没过 400 毫秒的拾取延迟。
    b.beats(6).unwrap();
    assert_eq!(b.count("iron_ingot"), 1);
}
