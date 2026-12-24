//! 大环和载具上的重力方块：下落、落定、漏出舱外、拆环交给外面（原单机用例，#3351）。
use super::cabin_ice::{beat, build, get_up, launch};
use super::carry::plain;
use super::clicks_ring::{go, step};
use crate::{creative, world, World};
use glam::Vec3;
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, AIR};

/// 下落体网格占的渲染编号段。
const FALL_IDS: std::ops::Range<u32> = (1 << 30)..(1 << 31);

/// 在出生点北边放一座花园环，等客户端看到它。
fn garden(b: &mut Stepper) -> u32 {
    let at = b.at(0, 0, 0);
    let feet = [at.x as f64, at.y as f64, at.z as f64];
    let ring = b
        .net
        .stage(move |s: &mut Scene<'_>| s.ring(feet).unwrap())
        .unwrap();
    for _ in 0..200 {
        if b.game.ring_landing().is_some() {
            // 环面的方块到手了，挂在环上的格子才看得见。
            for _ in 0..20 {
                step(b, FrameInput::default());
            }
            return ring;
        }
        step(b, FrameInput::default());
    }
    panic!("没看到大环");
}

fn drop_on_ring(b: &Stepper, ring: u32, cell: BlockPos) {
    b.net
        .stage(move |s: &mut Scene<'_>| {
            s.put_on_ring(ring, [cell.x, cell.y, cell.z], "sand")
                .unwrap();
        })
        .unwrap();
}

/// 服务端此刻在环上这一格记着什么。
fn on_ring(b: &Stepper, ring: u32, cell: BlockPos) -> String {
    b.net
        .stage(move |s: &mut Scene<'_>| {
            let at = [cell.x, cell.y, cell.z];
            s.block_on_ring(ring, at).unwrap().unwrap()
        })
        .unwrap()
}

fn sand_on_deck(b: &Stepper, ring: u32) -> bool {
    let mut cells = (-10..=10).flat_map(|du| (-2..=2).map(move |ds| (du, ds)));
    cells.any(|(du, ds)| on_ring(b, ring, BlockPos::new(2 + du, 0, 10 + ds)) == "base:sand")
}

#[test]
fn garden_ring_sand_falls_settles_and_its_mesh_is_retired() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    let ring = garden(&mut b);
    let start = BlockPos::new(2, 4, 10);
    drop_on_ring(&b, ring, start);

    let mut drawn = None;
    let mut saw_falling = false;
    for _ in 0..360 {
        step(&mut b, FrameInput::default());
        let eye = b.game.player().camera().eye.as_vec3();
        let draws = b.game.space_draws(eye, 256.0);
        if b.game.space_falling_count() > 0 {
            saw_falling = true;
            let fall = draws
                .frames
                .iter()
                .find(|f| f.bend.is_none() && FALL_IDS.contains(&f.id.0));
            drawn = fall.map(|f| f.id).or(drawn);
        } else if saw_falling {
            break;
        }
    }
    assert!(saw_falling, "花园环上的悬空沙块应按外层重力与旋转叠加下落");
    let drawn = drawn.expect("下落期间 space_draws 应输出独立 SpaceFrame");
    assert_eq!(b.game.space_falling_count(), 0);

    let mut retired = false;
    for _ in 0..6 {
        step(&mut b, FrameInput::default());
        if b.game.space_draws(Vec3::ZERO, 256.0).gone.contains(&drawn) {
            retired = true;
            break;
        }
    }
    assert!(retired, "落定后应通过 SpaceDraws::gone 回收网格");
    assert_eq!(on_ring(&b, ring, start), "base:air", "原格应腾空");
    assert!(sand_on_deck(&b, ring), "花园环沙块应落定在环面内甲板");
}

#[test]
fn clearing_a_ring_hands_midair_sand_to_the_world_with_its_velocity() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    // 人上环站着：交给外面的刚体要落在模拟范围里才会接着动。
    creative(&mut b);
    let ring = garden(&mut b);
    go(&mut b);
    let feet = b.game.deck_pose().expect("站在环上").feet;
    let [u, _, s] = feet.map(|v| v.floor() as i32);
    let at = BlockPos::new(0, 0, 0).offset([u + 3, 6, s]);
    drop_on_ring(&b, ring, at);
    for _ in 0..40 {
        step(&mut b, FrameInput::default());
        if b.game.space_falling_count() > 0 {
            break;
        }
    }
    assert_eq!(
        b.game.space_falling_count(),
        1,
        "拆环前应有 1 个在空中下落的沙块"
    );

    let cleared = b.net.replies.len();
    b.net.server_command("/ring clear".into());
    for _ in 0..40 {
        if !b.game.vehicles().is_empty() && b.net.replies.len() > cleared {
            break;
        }
        step(&mut b, FrameInput::default());
    }
    let said = &b.net.replies[cleared..];
    assert!(
        matches!(said, [(true, text)] if text.ends_with("cleared 1")),
        "应拆掉 1 座：{said:?}"
    );
    assert_eq!(b.game.space_falling_count(), 0);
    let loose = *b
        .game
        .vehicles()
        .first()
        .expect("未落定沙块应交接为外层无核心刚体");
    let pose0 = b.game.vehicle_pose(loose).expect("外层刚体姿态可用");
    let speed = glam::DVec3::from(pose0.velocity).length();
    assert!(speed > 1.0, "应携带旋转大环的切向初速度，实得 {speed:.3}");
    for _ in 0..10 {
        step(&mut b, FrameInput::default());
    }
    if let Some(pose1) = b.game.vehicle_pose(loose) {
        let moved = (glam::DVec3::from(pose1.at) - glam::DVec3::from(pose0.at)).length();
        assert!(
            moved > 0.1,
            "离舱的刚体应继续在世界运动，实得位移 {moved:.3}"
        );
    }
}

/// 平地上一辆带侧壁立柱的 5×5 木板小车，出发后人起身。车里的格子以核心为原点。
fn platform() -> (World, u32) {
    let mut w = plain();
    let b = &mut w.bench;
    let core = b.at(3, 2, -4);
    let mut parts = Vec::new();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let block = match (x, z) {
                (0, 0) => "base:vehicle_core:south",
                (1, 0) => "base:vehicle_engine",
                _ => "base:planks",
            };
            parts.push(([x, 0, z], block));
            if (x.abs(), z.abs()) == (2, 2) {
                parts.push(([x, -1, z], "base:vehicle_wheel"));
            }
        }
    }
    // 舱侧壁立柱，让贴墙放的悬空沙块和车体连着。
    for z in 0..=1 {
        parts.extend((1..=4).map(|y| ([-2, y, z], "base:planks")));
    }
    build(b, core, parts);
    launch(b, core);
    for _ in 0..5 {
        beat(b);
    }
    get_up(b);
    for _ in 0..30 {
        beat(b);
    }
    let key = b.game.vehicles()[0];
    (w, key.0)
}

fn put_aboard(b: &Stepper, key: u32, cell: [i32; 3], name: &'static str) {
    b.net
        .stage(move |s: &mut Scene<'_>| {
            let at = BlockPos::new(0, 0, 0).offset(cell);
            s.put_aboard(key, [at.x, at.y, at.z], name).unwrap();
        })
        .unwrap();
}

fn cell(b: &Stepper, key: u32, at: [i32; 3]) -> Option<BlockId> {
    let at = BlockPos::new(0, 0, 0).offset(at);
    let on = b.game.vehicles().into_iter().find(|k| k.0 == key).unwrap();
    b.game.space_block(on, at)
}

#[test]
fn vehicle_cabin_sand_falls_settles_and_hovers_without_gravity() {
    let (
        World {
            bench: mut b, _tmp, ..
        },
        key,
    ) = platform();
    let sand = b.block_id("base:sand");
    let (start, rest) = ([-1, 4, 0], [-1, 1, 0]);
    put_aboard(&b, key, start, "base:sand");
    let mut saw_falling = false;
    for _ in 0..240 {
        beat(&mut b);
        if b.game.space_falling_count() > 0 {
            saw_falling = true;
        } else if saw_falling {
            break;
        }
    }
    assert!(saw_falling, "载具内悬空沙块应进入下落");
    for _ in 0..10 {
        beat(&mut b);
    }
    assert_eq!(cell(&b, key, start), Some(AIR), "原格应腾空");
    assert_eq!(cell(&b, key, rest), Some(sand), "沙块应落定写回载具甲板");

    b.net.stage(|s: &mut Scene<'_>| s.weightless()).unwrap();
    for _ in 0..10 {
        beat(&mut b);
    }
    let float_at = [-1, 4, 1];
    put_aboard(&b, key, float_at, "base:sand");
    for _ in 0..90 {
        beat(&mut b);
        assert_eq!(b.game.space_falling_count(), 0);
    }
    assert_eq!(cell(&b, key, float_at), Some(sand), "零重力下沙块应悬停");
}

#[test]
fn vehicle_bottom_hole_lets_sand_out_into_the_world() {
    let (
        World {
            bench: mut b, _tmp, ..
        },
        key,
    ) = platform();
    let (hole, start) = ([-1, 0, 1], [-1, 3, 1]);
    put_aboard(&b, key, hole, "base:air");
    put_aboard(&b, key, start, "base:sand");

    let mut saw_in_space = false;
    let mut saw_outside = false;
    for _ in 0..360 {
        beat(&mut b);
        saw_in_space |= b.game.space_falling_count() > 0;
        if b.game.vehicles().len() >= 2 {
            saw_outside = true;
        } else if saw_outside && b.game.space_falling_count() == 0 {
            break;
        }
    }
    assert!(saw_in_space, "沙块应先在载具里下落");
    assert!(saw_outside, "漏出舱底的沙块应转为外层刚体");
    assert_eq!(cell(&b, key, start), Some(AIR));
    assert_eq!(cell(&b, key, hole), Some(AIR));
    assert_eq!(b.game.space_falling_count(), 0);
}
