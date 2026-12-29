//! 特色方块机动物理单元测试：弹跳木耳钩子、蜂蜜低跳、魂沙/蛛网减速、气泡柱、藤蔓与脚手架攀爬。

use glam::DVec3;
use mw_player::{
    bounce_kind, bounce_profile, is_mobility_fall_safe, Body, BubbleColumn, CellVec, DragZone,
    Medium, MoveInput, PlayerConfig, Surface, VoxelView,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct MobGrid {
    solids: BTreeMap<(i64, i64, i64), Surface>,
    webs: BTreeSet<(i64, i64, i64)>,
    bubbles: BTreeMap<(i64, i64, i64), BubbleColumn>,
    climbs: BTreeSet<(i64, i64, i64)>,
}

impl VoxelView for MobGrid {
    fn medium(&self, c: CellVec) -> Medium {
        if self.solids.contains_key(&(c.x, c.y, c.z)) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn surface(&self, c: CellVec) -> Surface {
        self.solids
            .get(&(c.x, c.y, c.z))
            .copied()
            .unwrap_or(Surface::Plain)
    }

    fn drag_zone(&self, c: CellVec) -> DragZone {
        if self.webs.contains(&(c.x, c.y, c.z)) {
            DragZone::Cobweb
        } else {
            DragZone::None
        }
    }

    fn bubble_column(&self, c: CellVec) -> BubbleColumn {
        self.bubbles
            .get(&(c.x, c.y, c.z))
            .copied()
            .unwrap_or(BubbleColumn::None)
    }

    fn climbable(&self, c: CellVec) -> bool {
        self.climbs.contains(&(c.x, c.y, c.z))
    }
}

#[test]
fn bounce_fungus_hooks_bounce_strongly_and_sneak_exempts_fall() {
    assert!(bounce_kind("base:bounce_fungus_large").is_some());
    assert!(bounce_kind("bounce_fungus_small").is_some());
    assert!(is_mobility_fall_safe("base:bounce_fungus_large", true));
    assert!(is_mobility_fall_safe("base:bounce_fungus_small", true));
    assert!(!is_mobility_fall_safe("base:slime_block", true));
    assert!(is_mobility_fall_safe("base:slime_block", false));
    assert!(is_mobility_fall_safe("base:cobweb", false));
    assert!(is_mobility_fall_safe("base:bubble_column_up", false));
    let large = bounce_profile(bounce_kind("base:bounce_fungus_large").unwrap());
    let small = bounce_profile(bounce_kind("base:bounce_fungus_small").unwrap());
    assert!(large.ratio > small.ratio && large.min_boost_speed > small.min_boost_speed);

    let mut world = MobGrid::default();
    for x in -2..=2 {
        for z in -2..=2 {
            world.solids.insert((x, 0, z), Surface::BounceFungusLarge);
        }
    }
    let cfg = PlayerConfig::default();
    let mut body = Body::new(DVec3::new(0.5, 4.0, 0.5), &cfg);
    let mut hit = None;
    for _ in 0..80 {
        let rep = body.step(&world, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
        if rep.landed.is_some() {
            hit = rep.landed;
            break;
        }
    }
    assert_eq!(hit.unwrap().fall, 0.0);
    assert!(body.vel.y >= 10.5, "大型弹跳木耳应强力弹起: {}", body.vel.y);

    let mut sneaking = Body::new(DVec3::new(0.5, 10.0, 0.5), &cfg);
    sneaking.crouching = true;
    let sneak = MoveInput {
        sneak: true,
        ..Default::default()
    };
    let mut s_hit = None;
    for _ in 0..100 {
        let rep = sneaking.step(&world, &cfg, 0.0, &sneak, 1.0 / 60.0);
        if rep.landed.is_some() {
            s_hit = rep.landed;
            break;
        }
    }
    assert_eq!(s_hit.unwrap().fall, 0.0, "木耳潜行落面应抑弹且免伤");
    assert_eq!(sneaking.vel.y, 0.0);
}

#[test]
fn honey_limits_jump_and_soul_sand_slows_walking() {
    let mut honey = MobGrid::default();
    let mut plain = MobGrid::default();
    let mut soul = MobGrid::default();
    for x in -20..=20 {
        for z in -20..=20 {
            honey.solids.insert((x, 0, z), Surface::Honey);
            plain.solids.insert((x, 0, z), Surface::Plain);
            soul.solids.insert((x, 0, z), Surface::SoulSand);
        }
    }
    let cfg = PlayerConfig::default();
    let peak = |w: &MobGrid| {
        let mut b = Body::new(DVec3::new(0.5, 1.0, 0.5), &cfg);
        b.step(w, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
        let jump = MoveInput {
            jump: true,
            ..Default::default()
        };
        let mut max_y = b.pos.y;
        for step in 0..50 {
            let inp = if step == 0 {
                jump
            } else {
                MoveInput::default()
            };
            b.step(w, &cfg, 0.0, &inp, 1.0 / 60.0);
            max_y = max_y.max(b.pos.y);
        }
        max_y - 1.0
    };
    let (h_jump, p_jump) = (peak(&honey), peak(&plain));
    assert!(
        p_jump > 1.1 && h_jump < 0.4,
        "honey={h_jump} plain={p_jump}"
    );

    let walk = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    let dist = |w: &MobGrid| {
        let mut b = Body::new(DVec3::new(0.5, 1.0, 0.5), &cfg);
        b.step(w, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
        for _ in 0..90 {
            b.step(w, &cfg, 0.0, &walk, 1.0 / 60.0);
        }
        (0.5 - b.pos.z).abs()
    };
    let (s_dist, p_dist) = (dist(&soul), dist(&plain));
    assert!(s_dist < p_dist * 0.55, "soul={s_dist} plain={p_dist}");
}

#[test]
fn cobweb_slows_and_exempts_fall_and_bubbles_lift_or_pull() {
    let mut world = MobGrid::default();
    world.solids.insert((0, 0, 0), Surface::Plain);
    for y in 1..=6 {
        world.webs.insert((0, y, 0));
    }
    let cfg = PlayerConfig::default();
    let mut b = Body::new(DVec3::new(0.5, 6.0, 0.5), &cfg);
    b.vel.y = -20.0;
    let mut landed = None;
    for _ in 0..600 {
        let rep = b.step(&world, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
        assert!(b.vel.y >= -cfg.cobweb_sink_speed - 0.05);
        if rep.landed.is_some() {
            landed = rep.landed;
            break;
        }
    }
    assert_eq!(landed.expect("应穿蛛网落地").fall, 0.0);

    let mut bub = MobGrid::default();
    for y in 1..=6 {
        bub.bubbles.insert((0, y, 0), BubbleColumn::Up);
    }
    let mut rider = Body::new(DVec3::new(0.5, 1.5, 0.5), &cfg);
    for _ in 0..40 {
        rider.step(&bub, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
    }
    assert!(
        rider.pos.y > 4.5 && rider.vel.y > 6.0,
        "y={} vy={}",
        rider.pos.y,
        rider.vel.y
    );

    let mut down = MobGrid::default();
    for y in 1..=6 {
        down.bubbles.insert((0, y, 0), BubbleColumn::Down);
    }
    let mut sinker = Body::new(DVec3::new(0.5, 5.5, 0.5), &cfg);
    for _ in 0..40 {
        sinker.step(&down, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
    }
    assert!(
        sinker.pos.y < 3.5 && sinker.vel.y < -4.0,
        "y={} vy={}",
        sinker.pos.y,
        sinker.vel.y
    );
}

#[test]
fn vines_and_scaffolding_climb_hover_and_support_far_coords() {
    let base_x: i64 = 1_000_000_000_000;
    let mut world = MobGrid::default();
    world.solids.insert((base_x, 0, 0), Surface::Plain);
    for y in 1..=10 {
        world.climbs.insert((base_x, y, 0));
    }
    let cfg = PlayerConfig::default();
    let mut b = Body::new(DVec3::new(base_x as f64 + 0.5, 2.0, 0.5), &cfg);
    let jump = MoveInput {
        jump: true,
        ..Default::default()
    };
    for _ in 0..60 {
        b.step(&world, &cfg, 0.0, &jump, 1.0 / 60.0);
    }
    assert!(b.pos.y > 4.0, "应沿藤蔓/脚手架爬升: {}", b.pos.y);

    let y_hover = b.pos.y;
    let sneak = MoveInput {
        sneak: true,
        ..Default::default()
    };
    for _ in 0..60 {
        b.step(&world, &cfg, 0.0, &sneak, 1.0 / 60.0);
    }
    assert!(
        (b.pos.y - y_hover).abs() < 0.25 && b.vel.y.abs() < 0.05,
        "潜行悬停: before={y_hover} after={} vel={}",
        b.pos.y,
        b.vel.y
    );
}
