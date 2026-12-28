//! 浮着的船，船舱里那几格主世界仍然是水：画面和准星都不该把它当水。
use super::carry::{corner, fill, plain};
use super::kits::{board, put_down};
use crate::World;
use glam::DVec3;
use mw_net_glue::Stepper;
use mw_player::FrameInput;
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

/// 玩家在船舷上拆一格、放回去：干舱跟着没了又回来。船搁在平地上，不掺进水。
#[test]
fn breaking_and_placing_a_side_block_updates_the_dry_hold() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    put_down(&mut b, "vehicle_kit_boat", [0.5, 1.0, -2.5]);
    let key = b.game.vehicles()[0];
    let dry = |b: &Stepper| {
        b.game.dry_hulls().first().map(|h| {
            let (lo, size) = (h.hull.lo(), h.hull.size());
            let mut cells = Vec::new();
            for x in 0..size[0] as i32 {
                for y in 0..size[1] as i32 {
                    for z in 0..size[2] as i32 {
                        let c = [x + lo[0], y + lo[1], z + lo[2]];
                        if h.hull.contains(DVec3::from(c.map(f64::from)) + 0.5) {
                            cells.push(c);
                        }
                    }
                }
            }
            cells
        })
    };
    let before = dry(&b).expect("该有一个船舱");
    // 最低一层里最靠西的干格子，它西边那一格就是船舷。
    let inner = *before.iter().min_by_key(|c| (c[1], c[0], c[2])).unwrap();
    let wall = BlockPos::new(
        Coord::from(inner[0] - 1),
        Coord::from(inner[1]),
        Coord::from(inner[2]),
    );
    let id = b.game.space_block(key, wall).expect("船舷上有方块");
    let name = b.game.registry().def(id).unwrap().name.clone();
    let point = |b: &Stepper, at: [f32; 3]| b.game.deck_point(key.0, at).unwrap().as_vec3();
    let [x, y, z] = inner.map(|v| v as f32);

    // 站到船舷外面两格，隔空对着它的外侧面挖。
    let stand = point(&b, [x - 3.0, y, z + 0.5]);
    b.command(format!("/tp {} {} {}", stand.x, stand.y, stand.z), |_| true)
        .unwrap();
    b.beats(20).unwrap();
    let face = point(&b, [x - 1.0, y + 0.5, z + 0.5]) - corner(&b);
    b.aim(face.to_array());
    assert_eq!(
        b.game.space_aim().map(|a| a.cell),
        Some([wall.x, wall.y, wall.z])
    );
    let hold = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    let gone = (0..600).any(|_| {
        b.frame(hold);
        b.game.space_block(key, wall) != Some(id)
    });
    assert!(gone, "一直没挖动 {name}");
    b.settle().unwrap();
    b.beats(20).unwrap();
    let holed = dry(&b);
    assert!(
        holed.as_ref().is_none_or(|d| !d.contains(&inner)),
        "舷侧开了洞，{inner:?} 不该还是干的：{holed:?}"
    );

    // 从洞口看下去，对着洞底那块的顶面放回一格。
    assert_eq!(name, "base:planks");
    b.hold("plank", 1).unwrap();
    let floor = point(&b, [x - 0.5, y, z + 0.5]) - corner(&b);
    b.aim(floor.to_array());
    b.click().unwrap();
    b.until("放回去了", |b| {
        b.game.space_block(key, wall) == Some(id)
    })
    .unwrap();
    b.beats(10).unwrap();
    assert_eq!(dry(&b), Some(before), "补上以后和原来一样");
}
