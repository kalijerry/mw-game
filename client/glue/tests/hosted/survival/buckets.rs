//! 水桶：舀水源、放回去；创造模式桶不变；对着箱子右键只开箱。
use crate::{creative, right_click, world};
use mw_net_glue::Stepper;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 低头看脚下，返回视线上 `t` 格处的格。
fn cell_ahead(b: &mut Stepper, t: f32) -> BlockPos {
    crate::look_down(b);
    let pos = b.game.player().body.pos;
    let eye = pos.as_vec3() + glam::Vec3::Y * b.game.player().cfg.eye_height;
    let p = eye + b.game.player().look.direction() * t;
    let [x, y, z] = p.to_array().map(|v| v.floor() as Coord);
    BlockPos::new(x, y, z)
}

fn set(b: &mut Stepper, pos: BlockPos, block: &str) {
    let id = b.block_id(block);
    let line = format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z);
    b.command(line, |b| b.game.block(pos) == Some(id)).unwrap();
}

#[test]
fn an_empty_bucket_scoops_a_source_and_a_full_one_places_it_back() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("bucket", 3).unwrap();
    let spot = cell_ahead(b, 1.2);
    set(b, spot, "base:water");
    right_click(b, spot);
    assert_eq!(b.game.block(spot), Some(mw_world::AIR), "水源被舀走");
    b.until("背包", |b| b.count("bucket") == 2).unwrap();
    assert_eq!(b.count("bucket_water"), 1, "背包里多了一桶水");
    // 手持水桶对着脚下的地面放：地面上方出现水源，水桶换回空桶。
    let water = b.items.id("bucket_water").unwrap();
    let slot = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|x| x.item == water))
        .expect("水桶在快捷栏里");
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();
    right_click(b, spot);
    assert_eq!(
        b.game.block(spot),
        Some(b.block_id("base:water")),
        "放出水源"
    );
    b.until("水桶变回空桶", |b| {
        (b.count("bucket"), b.count("bucket_water")) == (3, 0)
    })
    .unwrap();
}

#[test]
fn creative_buckets_are_not_used_up_and_other_fluids_are_left_alone() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    b.hold("bucket", 1).unwrap();
    let spot = cell_ahead(b, 1.2);
    set(b, spot, "base:lava");
    right_click(b, spot);
    assert_eq!(b.game.block(spot), Some(mw_world::AIR), "创造模式也能舀");
    assert_eq!(
        (b.count("bucket"), b.count("bucket_lava")),
        (1, 0),
        "桶不变"
    );
    // 满熔岩桶放下后，桶仍是满的。
    b.hold("bucket_lava", 1).unwrap();
    right_click(b, spot);
    assert_eq!(b.count("bucket_lava"), 1);
    // 氢气桶不会往世界里放东西。
    b.hold("bucket_hydrogen", 1).unwrap();
    right_click(b, spot);
    assert_eq!(b.count("bucket_hydrogen"), 1);
}

#[test]
fn right_clicking_a_chest_with_a_water_bucket_only_opens_the_chest() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("bucket_water", 1).unwrap();
    let chest = crate::feet(b).offset([0, -1, 0]);
    let above = chest.offset([0, 1, 0]);
    set(b, chest, "base:chest");
    crate::look_down(b);
    right_click(b, above);
    assert!(b.chest(chest).unwrap().is_some(), "那里是个箱子");
    assert_eq!(b.game.block(above), Some(mw_world::AIR), "开箱时不倒水");
    assert_eq!(b.count("bucket_water"), 1, "开箱时不耗水桶");
}

#[test]
fn an_empty_bucket_reaches_the_source_behind_flowing_water() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("bucket", 1).unwrap();
    let spot = cell_ahead(b, 1.2);
    set(b, spot, "base:water");
    // 等水流开：视线先穿过流动格才碰到源。
    b.beats(100).unwrap();
    right_click(b, spot);
    assert_eq!(b.count("bucket_water"), 1, "舀到的是水源");
}

#[test]
fn sneaking_with_empty_hands_still_opens_the_chest() {
    let mut w = world(2026);
    let b = &mut w.bench;
    let chest = crate::feet(b).offset([0, -1, 0]);
    set(b, chest, "base:chest");
    crate::look_down(b);
    let mut input = FrameInput::default();
    input.movement.sneak = true;
    b.frame(input);
    input.use_pressed = true;
    input.use_held = true;
    b.frame(input);
    b.until("开箱", |b| b.opened == Some(chest)).unwrap();
}
