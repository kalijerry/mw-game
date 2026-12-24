//! 浮着的船，船舱里那几格主世界仍然是水：画面和准星都不该把它当水。
use super::carry::{fill, plain};
use super::kits::{board, put_down};
use crate::World;
use glam::DVec3;
use mw_net_glue::Stepper;
use mw_world::{BlockPos, BlockRegistry, Coord};

/// 主世界里这一点是不是水。
fn wet(b: &Stepper, at: DVec3) -> bool {
    let [x, y, z] = at.floor().to_array().map(|v| v as Coord);
    let block = b.game.block(BlockPos::new(x, y, z));
    block.is_some_and(|id| b.game.registry().fluid(id).is_some())
}

/// 从 `from` 正往下看两格，信息卡写的是什么。
fn below(b: &mut Stepper, from: DVec3) -> Option<String> {
    let player = b.game.player_mut();
    let feet = from - DVec3::Y * f64::from(player.cfg.eye_height);
    player.teleport(feet.as_vec3());
    player.look.pitch = -std::f32::consts::FRAC_PI_2 + 0.01;
    b.game
        .look_aimed(None, false, None)
        .map(|i| i.lines[0].clone())
}

#[test]
fn the_water_outside_does_not_show_inside_a_floating_boat() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    fill(&mut b, [-6, -2, -30], [6, 0, -1], "base:water");
    put_down(&mut b, "vehicle_kit_boat", [0.5, 1.0, -2.5]);
    let key = b.game.vehicles()[0];
    let hulls = b.game.dry_hulls();
    let [hull] = hulls.as_slice() else {
        panic!("该有一个船舱：{hulls:?}");
    };
    // 船舱里泡在水线以下的那些点。
    let (lo, size) = (hull.hull.lo(), hull.hull.size());
    let mut sunk = Vec::new();
    for x in 0..size[0] as i32 {
        for y in 0..size[1] as i32 {
            for z in 0..size[2] as i32 {
                let inside = DVec3::from([x + lo[0], y + lo[1], z + lo[2]].map(f64::from)) + 0.5;
                let at = b
                    .game
                    .deck_point(key.0, inside.to_array().map(|v| v as f32));
                let at = at.unwrap();
                if hull.hull.contains(inside) && wet(&b, at) {
                    sunk.push(at);
                }
            }
        }
    }
    assert!(!sunk.is_empty(), "船舱该有一部分在水线以下");
    for at in &sunk {
        assert!(b.game.in_dry_hull(*at));
        assert!(b.game.submerged_at(*at).is_none(), "舱里不算泡在水里：{at}");
    }
    // 船外同样深的地方仍然是水。取最深的那点，免得正好在水面上下。
    sunk.sort_by(|a, b| a.y.total_cmp(&b.y));
    let outside = sunk[0] + DVec3::X * 5.0;
    let outside = if wet(&b, outside) {
        outside
    } else {
        sunk[0] - DVec3::X * 5.0
    };
    assert!(wet(&b, outside) && !b.game.in_dry_hull(outside));
    assert!(b.game.submerged_at(outside).is_some());

    let seen = below(&mut b, outside + DVec3::Y * 2.0);
    let water = seen.expect("船外往下看到水");

    board(&mut b);
    b.game.player_mut().look.pitch = -1.0;
    b.beats(5).unwrap();
    let seen = b
        .game
        .look_aimed(None, false, None)
        .map(|i| i.lines[0].clone());
    assert_ne!(seen, Some(water), "坐着往舱底看");
}
