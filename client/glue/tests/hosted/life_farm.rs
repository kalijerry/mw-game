//! 露天作物与野生植物：播种、插作物架、采浆果、割纤维草、挖走、刮树脂。
use super::life_campfire::{aim_block, select};
use super::{right_click, world};
use mw_net_glue::Stepper;
use mw_world::AIR;

/// 玩家东边两格，台面上。
const SPOT: [i32; 3] = [2, 0, 0];

/// 右键点 `SPOT` 的顶面。
fn use_top(b: &mut Stepper) {
    b.aim([2.5, 1.0, 0.5]);
    let at = b.at(SPOT[0], SPOT[1], SPOT[2]);
    right_click(b, at);
}

/// 右键点 `SPOT` 上的植物。
fn use_plant(b: &mut Stepper) {
    aim_block(b, SPOT);
    let at = b.at(SPOT[0], SPOT[1], SPOT[2]);
    right_click(b, at);
}

#[test]
fn a_field_crop_is_tilled_and_planted() {
    let mut w = world(101);
    let b = &mut w.bench;
    b.set(SPOT, "base:dirt").unwrap();
    b.hold("wooden_hoe", 1).unwrap();
    b.hold("seed_carrot", 4).unwrap();
    select(b, "wooden_hoe");
    use_top(b);
    select(b, "seed_carrot");
    use_top(b);
    let above = b.at(2, 1, 0);
    assert_eq!(b.game.block(above), Some(b.block_id("base:crop_carrot_s1")));
    assert_eq!(b.count("seed_carrot"), 3);
}

#[test]
fn a_crop_stick_goes_up_on_farmland() {
    let mut w = world(101);
    let b = &mut w.bench;
    b.set(SPOT, "base:farmland").unwrap();
    b.hold("crop_stick", 2).unwrap();
    use_top(b);
    let above = b.at(2, 1, 0);
    let stick = b.block_id("base:crop_stick_double");
    assert_eq!(b.game.block(above), Some(stick));
    assert_eq!(b.count("crop_stick"), 1);
}

#[test]
fn a_wild_berry_bush_is_picked_with_the_use_key() {
    let mut w = world(101);
    let b = &mut w.bench;
    b.set(SPOT, "base:wild_berry_bush").unwrap();
    use_plant(b);
    let at = b.at(SPOT[0], SPOT[1], SPOT[2]);
    let picked = b.block_id("base:wild_berry_bush_picked");
    assert_eq!(b.game.block(at), Some(picked));
}

#[test]
fn fiber_grass_is_cut_dug_up_and_a_resin_log_scraped() {
    let mut w = world(101);
    let b = &mut w.bench;
    let at = b.at(SPOT[0], SPOT[1], SPOT[2]);
    // 空手割。
    b.set(SPOT, "base:wild_fiber_grass").unwrap();
    use_plant(b);
    let cut = b.block_id("base:wild_fiber_grass_cut");
    assert_eq!(b.game.block(at), Some(cut));
    b.hold("tool_transplant_spade", 1).unwrap();
    b.hold("tool_scraper", 1).unwrap();
    select(b, "tool_transplant_spade");
    b.set(SPOT, "base:wild_fiber_grass_cut").unwrap();
    use_plant(b);
    assert_eq!(b.game.block(at), Some(AIR));
    select(b, "tool_scraper");
    b.set(SPOT, "base:log_resin").unwrap();
    use_plant(b);
    assert_eq!(b.game.block(at), Some(b.block_id("base:log_resin")));
}
