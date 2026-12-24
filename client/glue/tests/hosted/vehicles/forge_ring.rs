//! 熔星炉整机：成形后外环自动能走；从平台沿楼梯塔上桥、踏上环、绕炉心一圈、再回到桥上；
//! 存档重开环还在，拆掉控制器、人也离开后环就收走（原单机用例，#3351）。
//! 走到视距外整座仍照粗网格画着。
//!
//! 台架一帧 0.05 秒，原用例是 1/60 秒，下面按帧数给的时限都折成同样长的时间。
mod afar;
mod jump;
mod moves;

use super::clicks_ring::{stay, step};
use crate::{creative, view};
use glam::{Vec2, Vec3};
use moves::{forward, on, spot, steer, walk_to, walk_to_local};
use mw_crew::Order;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec, Scene};
use mw_play::Mode;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use mw_worldgen::FLAT_SURFACE;

/// 控制器。炉心在它北边 50 格，平台底面贴着地面。
const AT: BlockPos = BlockPos::new(8, FLAT_SURFACE as Coord + 2, 58);

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 4,
        radius_v: 3,
        threads: 4,
        ..view()
    }
}

/// 走拍直到 `done`。
fn wait(b: &mut Stepper, what: &str, done: impl FnMut(&mut Stepper) -> bool) {
    b.beats_until(what, 3_000, done).unwrap();
}

fn tp(b: &mut Stepper, to: Vec3) {
    let at = glam::DVec3::from(to.to_array().map(f64::from));
    b.command(format!("/tp {} {} {}", to.x, to.y, to.z), |b| {
        let p = b.game.player().body.pos;
        (p.x - at.x).hypot(p.z - at.z) < 1.0 && !b.game.teleporting()
    })
    .unwrap();
}

/// 在控制器处下令搭建，人让开，等整座成形、环出现。
fn raise(b: &mut Stepper) {
    creative(b);
    tp(b, Vec3::new(11.5, AT.y as f32, 60.5));
    wait(b, "控制器处载入", |b| b.game.block(AT).is_some());
    b.net
        .stage(|s: &mut Scene<'_>| {
            s.put([AT.x, AT.y, AT.z], "star_forge_core_controller")
                .unwrap();
            s.land().unwrap();
        })
        .unwrap();
    b.beats(20).unwrap();
    assert!(b.game.ring_landing().is_none(), "没成形不该有环");
    assert!(b.game.request_crew([AT.x, AT.y, AT.z], Order::Build));
    b.frame(FrameInput::default());
    b.settle().unwrap();
    wait(b, "开工", |b| !b.net.told.is_empty());
    let cells = b.net.told[0].strip_prefix("创造模式直接搭建，共 ");
    let cells = cells.and_then(|t| t.strip_suffix(" 格"));
    let cells: usize = cells.expect("应说明格数").parse().unwrap();
    assert!(cells > 100_000, "{cells}");
    b.beats(300).unwrap();
    let start = spot(-4.5, 36.0);
    b.net
        .server_command(format!("/tp {} {} {}", start.x, AT.y, start.y));
    wait(b, "搭完", |b| b.net.told.iter().any(|t| t == "搭建完成"));
    wait(b, "成形后出现环", |b| b.game.ring_landing().is_some());
    b.command("/gamemode survival".into(), |_| true).unwrap();
    b.mode = Mode::Survival;
    b.beats(5).unwrap();
}

#[test]
fn walk_from_the_platform_onto_the_ring_and_all_the_way_round() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(5)
    };
    create_world_with(&dir, &spec).unwrap();
    let mut b = Stepper::open(&dir, cfg()).unwrap();
    raise(&mut b);

    // 平台上起步，一级级走上去，不用跳。
    let floor = AT.y as f32;
    let start = spot(-4.5, 36.0);
    tp(&mut b, Vec3::new(start.x, floor, start.y));
    wait(&mut b, "站稳", |b| b.game.player().body.on_ground);
    let corners = [(-4.5, 30.5), (3.5, 30.5), (3.5, 22.5), (-4.5, 22.5)];
    for turn in 0..=14 {
        let (x, z) = corners[turn % 4];
        let here = b.game.player().body.pos;
        assert!(walk_to(&mut b, spot(x, z), 134), "第 {turn} 段卡在 {here}");
        let up = b.game.player().body.pos.y as f32 - floor;
        assert!((up - 3.0 * turn as f32).abs() < 0.1, "第 {turn} 段高 {up}");
        assert!(b.game.on_space().is_none(), "楼梯上不该被环吸走");
    }
    // 在塔顶跳一下也不会被吸走。
    step(&mut b, forward(true));
    for _ in 0..20 {
        step(&mut b, FrameInput::default());
        assert!(b.game.on_space().is_none());
    }
    assert!(walk_to(&mut b, spot(0.0, 20.0), 134));
    assert!(walk_to(&mut b, spot(0.0, 13.2), 134));
    assert!(b.game.on_space().is_none());

    // 往前踏一步就在环上。
    for _ in 0..20 {
        if b.game.on_space().is_some() {
            break;
        }
        walk_to(&mut b, spot(0.0, 5.0), 1);
    }
    let (_, feet) = b.game.on_space().expect("应踏上环");
    stay(&mut b, 10);
    assert!(b.game.player().body.on_ground, "{feet}");

    // 转身跑向并跳回桥上，站稳时已经不在环上；再踏上环。
    for i in 0..80 {
        let p = b.game.player().body.pos.as_vec3();
        let way = spot(0.0, 18.0) - Vec2::new(p.x, p.z);
        b.game.player_mut().look.yaw = way.x.atan2(-way.y);
        let jump = b.game.on_space().is_some() && i >= 4 && i % 8 == 0;
        step(&mut b, forward(jump));
        if b.game.on_space().is_none() && b.game.player().body.on_ground {
            break;
        }
    }
    let p = b.game.player().body.pos.as_vec3();
    assert!(b.game.on_space().is_none(), "没跳回桥上：{p}");
    assert!((41.4..42.6).contains(&(p.y - floor)), "没站在桥面上：{p}");
    for _ in 0..80 {
        walk_to(&mut b, spot(0.0, 5.0), 1);
        if b.game.on_space().is_some() && b.game.player().body.on_ground {
            break;
        }
    }
    let (key, feet) = b.game.on_space().expect("应再踏上环");

    // 沿圆边走到护栏的口，再到步道上跑一整圈。格子坐标 x 沿圈，z 沿截面。
    let gate = ((feet.x as f32 - 24.0) / 32.0).round() * 32.0 + 24.0;
    for _ in 0..300 {
        let p = on(&b).expect("沿圆边走不该掉下去");
        if (gate - p.x).abs() < 0.3 {
            break;
        }
        steer(&mut b, Vec2::new(gate - p.x, 0.0));
    }
    for _ in 0..100 {
        let p = on(&b).unwrap();
        if (p.z - 10.5).abs() < 0.3 {
            break;
        }
        steer(&mut b, Vec2::new(0.0, 10.5 - p.z));
    }
    let p = on(&b).unwrap();
    assert!(
        (p.z - 10.5).abs() < 0.3 && p.y.abs() < 0.1,
        "没走到步道：{p}"
    );
    let (mut gone, mut last, mut highest) = (0.0, p.x, 0.0f32);
    for _ in 0..3000 {
        let p = on(&b).expect("绕圈时不该掉下去");
        let moved = (p.x - last + 240.0).rem_euclid(480.0) - 240.0;
        (gone, last) = (gone + moved, p.x);
        let (eye, _) = b.game.space_camera().unwrap();
        highest = highest.max(eye[1] as f32 - floor);
        if gone >= 480.0 {
            break;
        }
        steer(&mut b, Vec2::new(1.0, (10.5 - p.z) * 0.2));
    }
    assert!(gone >= 480.0, "只走了 {gone} 格");
    assert!(highest > 175.0, "没有走到环顶：{highest}");

    // #2672：环顶外侧受主世界重力作用（起跳立即按重力减速并落回，不飘出 16 格）。
    // 先沿横路翻到外侧甲板（z = 50），走到环顶（u = 240）后按一次跳。
    let cur = on(&b).unwrap();
    let cross_u = ((cur.x - 24.0) / 32.0).round() * 32.0 + 24.0;
    walk_to_local(&mut b, Vec2::new(cross_u, 10.5));
    walk_to_local(&mut b, Vec2::new(cross_u, 50.5));
    for _ in 0..2667 {
        let p = on(&b).expect("沿外侧前往环顶途中不应脱离");
        if b.game.space_view().is_some_and(|(_, up)| up.y > 0.95) {
            break;
        }
        steer(&mut b, Vec2::new(1.0, (50.5 - p.z) * 0.2));
    }
    assert!(!b.game.is_ring_vacuum(key), "熔星炉维修环不得标记为真空");
    jump::check_top_jump(&mut b, key, |b| b.game.on_space());

    b.close(&dir).unwrap();

    // 存档重开，环还在，不会多出一座。
    let mut b = Stepper::resume(&dir, cfg()).unwrap();
    wait(&mut b, "重开后载入", |b| b.game.block(AT).is_some());
    b.beats(20).unwrap();
    assert_eq!(
        b.game.on_space().map(|(k, _)| k),
        Some(key),
        "重开后还站在环上"
    );
    let from = b.net.replies.len();
    b.command("/ring clear".into(), |b| b.net.replies.len() > from)
        .unwrap();
    let said = &b.net.replies[from..];
    assert!(
        matches!(said, [(true, text)] if text.ends_with("cleared 0")),
        "熔星炉的环不归命令拆：{said:?}"
    );
    b.net
        .stage(|s: &mut Scene<'_>| {
            s.put([AT.x, AT.y, AT.z], "air").unwrap();
            s.land().unwrap();
        })
        .unwrap();
    b.beats(20).unwrap();
    assert!(b.game.on_space().is_some(), "人还站着，环不能从脚下消失");
    let ground = spot(-4.5, 36.0);
    tp(&mut b, Vec3::new(ground.x, AT.y as f32, ground.y));
    wait(&mut b, "人走后收走环", |b| {
        b.game.ring_landing().is_none()
    });
}

#[test]
fn the_whole_forge_is_still_drawn_from_beyond_the_loaded_range() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(5)
    };
    create_world_with(&dir, &spec).unwrap();
    // 走回来要让整座炉体让给真方块。房主视距上下最多 8 区块，人要站在半腰才装得下它。
    let wide = StreamConfig {
        radius_h: 8,
        radius_v: 8,
        ..cfg()
    };
    let mut b = Stepper::open(&dir, wide.clone()).unwrap();
    raise(&mut b);

    // 在炉子半腰垫一格，站上去存档，重开后走远了看。
    let perch = [AT.x - 30, AT.y + 94, AT.z - 50];
    let spare = BlockPos::new(perch[0], perch[1], perch[2]);
    // 高处的区块可能还在路上。
    wait(&mut b, "垫脚处载入", |b| b.game.block(spare).is_some());
    assert_eq!(b.game.block(spare), Some(mw_world::AIR), "垫脚处应空着");
    b.net
        .stage(move |s: &mut Scene<'_>| {
            s.put(perch, "stone").unwrap();
            s.land().unwrap();
        })
        .unwrap();
    b.beats(5).unwrap();
    tp(
        &mut b,
        Vec3::new(AT.x as f32 - 29.5, AT.y as f32 + 95.0, AT.z as f32 - 49.5),
    );
    wait(&mut b, "站稳", |b| b.game.player().body.on_ground);
    b.close(&dir).unwrap();
    let mut b = Stepper::resume(&dir, wide).unwrap();
    wait(&mut b, "重开后载入", |b| {
        b.game.block(AT).is_some() && b.game.ring_landing().is_some()
    });
    afar::whole(&mut b);
    b.close(&dir).unwrap();
}
