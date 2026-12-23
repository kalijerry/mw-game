//! 火焰认矿：矿石不消耗、泥土消耗一块，火按矿依次变色，到时变回来，存档里不留颜色。
use crate::{right_click, view, world, World};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};

/// 篝火摆在脚边台面上。
const FIRE: [i32; 3] = [1, 0, 0];

/// 准星对准 `rel` 那格实际形状的中心：花草、篝火这类小方块，格子中心处可能是空的。
pub(super) fn aim_block(b: &mut Stepper, rel: [i32; 3]) {
    let p = b.at(rel[0], rel[1], rel[2]);
    let groups = b.game.outline_groups([p.x, p.y, p.z]);
    let shape = groups.first().and_then(|g| g.first()).copied();
    let (min, max) = shape.expect("目标格有轮廓");
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
}

/// 换到快捷栏里放着 `key` 的那一格。
pub(super) fn select(b: &mut Stepper, key: &str) {
    let item = b.items.id(key).expect(key);
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .expect(key);
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
}

/// 走 `beats` 拍后，篝火那一格是 `name`。
fn burns(b: &mut Stepper, beats: usize, name: &str) {
    let at = b.at(FIRE[0], FIRE[1], FIRE[2]);
    b.beats(beats).unwrap();
    b.sync(at).unwrap();
    assert_eq!(b.game.block(at), Some(b.block_id(name)), "应为 {name}");
}

fn put(b: &mut Stepper, p: BlockPos, name: &str) {
    let id = b.block_id(name);
    let line = format!("/setblock {} {} {} {name}", p.x, p.y, p.z);
    b.command(line, |b| b.game.block(p) == Some(id)).unwrap();
}

/// 等到服务端的提示送到。
fn hear(b: &mut Stepper) {
    b.until("火焰的提示", |b| !b.net.told.is_empty()).unwrap();
}

/// 清掉篝火附近天然的矿，让结果只由测试摆的矿决定。
fn clear_ores(b: &mut Stepper, at: BlockPos) {
    let ores: Vec<_> = ["copper", "tin", "zinc", "iron", "nickel"]
        .iter()
        .filter_map(|ore| b.game.registry().lookup(&format!("base:ore_{ore}")))
        .collect();
    let mut found = Vec::new();
    for y in -48..=0 {
        for z in -16..=16 {
            for x in -16..=16 {
                let p = at.offset([x, y, z]);
                if b.game.block(p).is_some_and(|id| ores.contains(&id)) {
                    found.push(p);
                }
            }
        }
    }
    for p in found {
        put(b, p, "base:stone");
    }
}

#[test]
fn ore_and_soil_colour_the_fire_and_it_fades_back() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.set(FIRE, "base:campfire").unwrap();
    let at = b.at(FIRE[0], FIRE[1], FIRE[2]);

    b.hold("copper_ore", 2).unwrap();
    aim_block(b, FIRE);
    b.net.told.clear();
    right_click(b, at);
    burns(b, 0, "base:campfire_copper");
    hear(b);
    assert_eq!(b.net.told.len(), 1, "{:?}", b.net.told);
    assert_eq!(b.count("copper_ore"), 2, "矿石不消耗");
    burns(b, 120, "base:campfire");

    clear_ores(b, at);
    b.hold("dirt", 3).unwrap();
    aim_block(b, FIRE);
    b.net.told.clear();
    right_click(b, at);
    burns(b, 0, "base:campfire");
    // 先收下“没有变色”，免得它算进下一次撒土的提示里。
    hear(b);
    assert_eq!(b.count("dirt"), 2, "撒掉一块泥土");

    put(b, at.offset([3, -4, 0]), "base:ore_tin");
    put(b, at.offset([4, -4, 0]), "base:ore_tin");
    put(b, at.offset([0, -5, 3]), "base:ore_copper");
    b.net.told.clear();
    right_click(b, at);
    burns(b, 0, "base:campfire_tin");
    hear(b);
    b.net.told.clear();
    burns(b, 110, "base:campfire_copper");
    assert_eq!(b.net.told.len(), 1, "{:?}", b.net.told);
    burns(b, 110, "base:campfire");
}

#[test]
fn a_coloured_fire_is_saved_as_a_plain_one() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.set(FIRE, "base:campfire").unwrap();
    let at = b.at(FIRE[0], FIRE[1], FIRE[2]);
    b.hold("iron_ore", 1).unwrap();
    aim_block(&mut b, FIRE);
    right_click(&mut b, at);
    burns(&mut b, 0, "base:campfire_iron");
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("篝火到手", |b| b.game.block(at).is_some()).unwrap();
    burns(&mut b, 0, "base:campfire");
}
