//! 跃迁珍珠弹道、跨帧率一致性、静滞舱气泡柱悬浮与活板门召回测试（含 64 位远坐标）。

use glam::{DVec3, Vec3};
use mw_player::pearl::{PearlEvent, PEARL_MAX_FLIGHT_MS, PEARL_SELF_DAMAGE};
use mw_player::{BubbleColumn, CellVec, Medium, VoxelView, WarpPearl};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct PearlWorld {
    solids: BTreeSet<(i64, i64, i64)>,
    water: BTreeSet<(i64, i64, i64)>,
    bubbles: BTreeMap<(i64, i64, i64), BubbleColumn>,
}

impl VoxelView for PearlWorld {
    fn medium(&self, c: CellVec) -> Medium {
        if self.solids.contains(&(c.x, c.y, c.z)) {
            Medium::Solid
        } else if self.water.contains(&(c.x, c.y, c.z)) {
            Medium::Liquid
        } else {
            Medium::Air
        }
    }

    fn bubble_column(&self, c: CellVec) -> BubbleColumn {
        self.bubbles
            .get(&(c.x, c.y, c.z))
            .copied()
            .unwrap_or(BubbleColumn::None)
    }
}

#[test]
fn pearl_hits_solid_wall_without_tunneling_and_emits_teleport() {
    let mut world = PearlWorld::default();
    for y in 0..=10 {
        for z in -2..=2 {
            world.solids.insert((12, y, z));
        }
    }
    let mut pearl = WarpPearl::launch(1, 7, DVec3::new(0.5, 4.0, 0.5), Vec3::new(1.0, 0.15, 0.0));
    let mut ev = PearlEvent::None;
    for _ in 0..120 {
        ev = pearl.step(&world, 1.0 / 60.0);
        if !matches!(ev, PearlEvent::None) {
            break;
        }
    }
    let PearlEvent::Teleport {
        owner,
        feet,
        cell,
        damage,
    } = ev
    else {
        panic!("预期命中墙面触发传送，实际 {ev:?}");
    };
    assert_eq!(owner, 7);
    assert_eq!(cell.x, 12);
    assert!(feet.x < 12.0, "应回退到墙前避免嵌体: {feet:?}");
    assert_eq!(damage, PEARL_SELF_DAMAGE);
}

#[test]
fn pearl_trajectory_matches_across_tick_rates() {
    let mut world = PearlWorld::default();
    for x in -5..=40 {
        for z in -5..=5 {
            world.solids.insert((x, 0, z));
        }
    }
    let run = |hz: u32| {
        let mut p = WarpPearl::launch(2, 1, DVec3::new(0.5, 2.0, 0.5), Vec3::new(1.0, 0.35, 0.0));
        let dt = 1.0 / hz as f32;
        for _ in 0..(hz * 4) {
            if let PearlEvent::Teleport { feet, .. } = p.step(&world, dt) {
                return feet;
            }
        }
        panic!("未落地");
    };
    let (a, b, c) = (run(30), run(60), run(120));
    assert!(
        a.distance(b) < 0.4 && b.distance(c) < 0.25,
        "{a:?} {b:?} {c:?}"
    );
}

#[test]
fn stasis_chamber_hovers_indefinitely_until_lid_closes_at_far_coord() {
    let fx: i64 = 1_000_000_000_000;
    let mut world = PearlWorld::default();
    for y in 1..=4 {
        world.water.insert((fx, y, 0));
        world.bubbles.insert((fx, y, 0), BubbleColumn::Up);
    }
    let mut p = WarpPearl::new(
        9,
        42,
        DVec3::new(fx as f64 + 0.5, 5.2, 0.5),
        Vec3::new(0.0, -3.0, 0.0),
    );
    let mut entered = false;
    for _ in 0..60 {
        if matches!(p.step_ms(&world, 50), PearlEvent::EnteredStasis { .. }) {
            entered = true;
            break;
        }
    }
    assert!(entered && p.is_stasis(), "应进入静滞悬浮状态");

    // 静滞期间超过飞行上限也不会超时或误触发。
    for _ in 0..((PEARL_MAX_FLIGHT_MS / 100) + 10) {
        let ev = p.step_ms(&world, 100);
        assert_eq!(ev, PearlEvent::None);
    }
    assert!(p.is_stasis());

    // 活板门在 y=5 闭合变成实心，下一步立即触发一键召回传送。
    world.solids.insert((fx, 5, 0));
    let recalled = p.step_ms(&world, 50);
    let PearlEvent::Teleport {
        owner,
        feet,
        damage,
        ..
    } = recalled
    else {
        panic!("活板门闭合应召回，实际 {recalled:?}");
    };
    assert_eq!(owner, 42);
    assert_eq!(damage, PEARL_SELF_DAMAGE);
    assert!((feet.x - (fx as f64 + 0.5)).abs() < 0.6);
    assert!(feet.y >= 4.5, "召回应位于静滞水面附近: {feet:?}");
}
