//! 布局预设卡：从一台二级机械臂上记下配方，套给另一台臂，再点一次擦卡，一级臂拒绝（原单机用例，#3351）。
use super::flower_kit::{press, value};
use super::machine_kit::frame;
use crate::kit::run_ms;
use crate::world;
use mw_net_glue::Stepper;
use mw_play::SiteValue;
use mw_player::FrameInput;

fn click_card(b: &mut Stepper, rel: [i32; 3]) {
    b.aim(rel.map(|v| v as f32 + 0.5));
    let out = frame(
        b,
        FrameInput {
            use_pressed: true,
            ..Default::default()
        },
    );
    assert!(out.opened.is_none(), "手持预设卡点机械臂不应打开页面");
    b.settle().unwrap();
    b.beats(2).unwrap();
}

fn saved(b: &Stepper) -> Option<Vec<u8>> {
    let stack = b.inv.held()?;
    b.items.entry(stack, "arm.recipe")
}

fn recipe(v: &'static str) -> Option<SiteValue> {
    Some(SiteValue::Key(v.into()))
}

#[test]
fn card_copies_recipe_between_arms_and_rejects_tier_one() {
    let mut w = world(941);
    let b = &mut w.bench;
    let (from, to, t1) = ([2, 1, 0], [-2, 1, 0], [0, 1, -2]);
    b.set(from, "base:infusion_arm_t2").unwrap();
    b.set(to, "base:infusion_arm_t2").unwrap();
    b.set(t1, "base:infusion_arm_t1").unwrap();
    run_ms(b, 250);
    let from_pos = b.at(from[0], from[1], from[2]);
    let to_pos = b.at(to[0], to[1], to[2]);

    let card = b.items.id("infusion_layout_card").unwrap();
    assert_eq!(b.items.get(card).max_stack, 1);

    // 先给源机械臂切到第一种配方。
    press(b, from_pos, "arm_next");
    run_ms(b, 100);
    assert_eq!(
        value(b, from_pos, "arm_recipe"),
        recipe("arm_resonance_crystal")
    );
    assert_eq!(value(b, to_pos, "arm_recipe"), recipe("arm_off"));
    b.hold("infusion_layout_card", 1).unwrap();

    // 一级臂不支持预设卡。
    click_card(b, t1);
    b.until("一级臂的回话", |b| {
        b.net.told.iter().any(|t| t.contains("一级臂"))
    })
    .unwrap();
    assert_eq!(saved(b), None);

    // 从源臂记卡。
    click_card(b, from);
    b.until("配方记到卡上", |b| {
        saved(b) == Some(b"resonance_crystal".to_vec())
    })
    .unwrap();

    // 套给目标臂。
    click_card(b, to);
    run_ms(b, 100);
    assert_eq!(
        value(b, to_pos, "arm_recipe"),
        recipe("arm_resonance_crystal")
    );

    // 目标臂已是同一配方，再点一次擦卡。
    click_card(b, to);
    b.until("卡擦干净", |b| saved(b).is_none()).unwrap();
}
