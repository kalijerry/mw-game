//! 粘液块弹跳免摔伤与蜂蜜块贴墙缓滑单元测试。

use glam::DVec3;
use mw_player::{Body, CellVec, Medium, MoveInput, PlayerConfig, Surface, VoxelView};
use std::collections::BTreeMap;

struct Grid {
    cells: BTreeMap<(i64, i64, i64), Surface>,
}

impl VoxelView for Grid {
    fn medium(&self, c: CellVec) -> Medium {
        if self.cells.contains_key(&(c.x, c.y, c.z)) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn surface(&self, c: CellVec) -> Surface {
        self.cells
            .get(&(c.x, c.y, c.z))
            .copied()
            .unwrap_or(Surface::Plain)
    }
}

#[test]
fn slime_bounces_without_fall_damage_and_crouch_stops_bounce() {
    let mut cells = BTreeMap::new();
    for x in -2..=2 {
        for z in -2..=2 {
            cells.insert((x, 0, z), Surface::Slime);
        }
    }
    let world = Grid { cells };
    let cfg = PlayerConfig::default();
    let mut body = Body::new(DVec3::new(0.5, 10.0, 0.5), &cfg);
    let mut landed = None;
    for _ in 0..80 {
        let rep = body.step(&world, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
        if rep.landed.is_some() {
            landed = rep.landed;
            break;
        }
    }
    let landed = landed.expect("应落到粘液块上");
    assert_eq!(landed.fall, 0.0, "粘液块弹跳应免坠落伤害");
    assert!(body.vel.y > 5.0, "非潜行应向上反弹，实际 {}", body.vel.y);
    assert!(!body.on_ground);

    let mut sneaking = Body::new(DVec3::new(0.5, 10.0, 0.5), &cfg);
    sneaking.crouching = true;
    let sneak_input = MoveInput {
        sneak: true,
        ..MoveInput::default()
    };
    let mut s_landed = None;
    for _ in 0..80 {
        let rep = sneaking.step(&world, &cfg, 0.0, &sneak_input, 1.0 / 60.0);
        if rep.landed.is_some() {
            s_landed = rep.landed;
            break;
        }
    }
    let s_landed = s_landed.expect("潜行应落到粘液块上");
    assert!(s_landed.fall > 8.0);
    assert_eq!(sneaking.vel.y, 0.0, "潜行应抑制弹跳");
}

#[test]
fn honey_wall_slows_fall_and_resets_fall_height() {
    let mut cells = BTreeMap::new();
    for y in 0..=15 {
        cells.insert((1, y, 0), Surface::Honey);
    }
    cells.insert((0, 0, 0), Surface::Plain);
    let world = Grid { cells };
    let cfg = PlayerConfig::default();
    let mut body = Body::new(DVec3::new(0.68, 12.0, 0.5), &cfg);
    body.vel.y = -15.0;
    let mut landed = None;
    for _ in 0..400 {
        let rep = body.step(&world, &cfg, 0.0, &MoveInput::default(), 1.0 / 60.0);
        if body.pos.y > 5.0 {
            assert!(
                body.vel.y >= -2.25 && body.vel.y < 0.0,
                "贴蜂蜜墙下落应被限速至缓滑速度，实际 {}",
                body.vel.y
            );
        }
        if rep.landed.is_some() {
            landed = rep.landed;
            break;
        }
    }
    let landed = landed.expect("沿蜂蜜墙应落到地面");
    assert!(
        landed.fall < 0.5,
        "蜂蜜墙缓滑应重置坠落高度，实际落差 {}",
        landed.fall
    );
}
