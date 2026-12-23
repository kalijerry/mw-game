//! 联机局里站上服务端给的大环：跟着转一整圈，身体脚踩环面、头朝环心，镜头不钻进环里；
//! 人和手按环上的灯受光；站立、离开和远景范围。
use glam::{DVec3, Vec2, Vec3};
use mw_forge_ring::wrap;
use mw_play::VoxelGame;
use mw_player::{FrameInput, ViewMode};
use mw_ring::RingShape;
use mw_scene::voxel::figure::{Pose, Style};
use mw_space_store::Wrap;
use mw_world::{BlockPos, BlockRegistry};
use std::time::{Duration, Instant};

mod third_person_online;
use third_person_online::{skinned, Online, CENTER};

/// 内侧地面离环心多远。
const FLOOR: f32 = 70.394;

/// 环在竖直的 xy 平面里，离轴线多远。
fn out(p: Vec3) -> f32 {
    (p - CENTER).truncate().length()
}

fn inward(p: Vec3) -> Vec3 {
    ((CENTER - p) * Vec3::new(1.0, 1.0, 0.0)).normalize()
}

#[test]
fn the_body_stands_on_the_ring_all_the_way_round() {
    let mut on_line = Online::open();
    let skin = skinned(["base:dirt", "base:dirt", "base:stone"]);
    on_line.receive(wrap().unwrap(), skin, 30.0);
    let key = on_line.key;
    on_line.game.set_ring_vacuum(key, true).unwrap();
    on_line.enter();

    let (mut on, mut lowest, mut highest) = (0, f32::MAX, f32::MIN);
    let mut last: Option<(Vec3, glam::Quat)> = None;
    for i in 0..2400 {
        // 上环以后抬头，镜头就要往地面那边退。
        let look = if i == 600 { -300.0 } else { 0.0 };
        let input = FrameInput {
            mouse_delta: Vec2::new(0.0, look),
            ..FrameInput::default()
        };
        let shown = on_line.frame(&input);
        let game = &on_line.game;
        let me = game.stance();
        let here = me.feet.as_vec3();
        let whole = me.turn * glam::Quat::from_rotation_y(-me.yaw);
        if let Some((feet, was)) = last {
            assert!(was.angle_between(whole) < 0.4, "第 {i} 帧身体突然转向");
            assert!(on == 0 || feet.distance(here) < 0.5, "第 {i} 帧身体跳开");
        }
        last = Some((here, whole));
        if game.on_space().is_none() || !game.player().body.on_ground {
            assert_eq!(on, 0, "第 {i} 帧离开了环");
            continue;
        }
        on += 1;
        if on < 120 {
            continue;
        }
        let inward = inward(here);
        assert!((me.turn * Vec3::Y).dot(inward) > 0.999, "头没有朝环心");
        assert!((out(here) - FLOOR).abs() < 0.05, "脚离地 {}", out(here));
        lowest = lowest.min(here.y);
        highest = highest.max(here.y);

        let (ahead, _) = game.space_view().unwrap();
        for mode in [ViewMode::Back, ViewMode::Front] {
            let (at, _) = game.render_view(mode, shown.camera.eye, ahead);
            assert!(
                out(at.as_vec3()) < FLOOR - 0.1,
                "第 {i} 帧镜头钻进环里：{}",
                out(at.as_vec3())
            );
            let far = at.distance(shown.camera.eye);
            let down = (at - shown.camera.eye).dot(inward.as_dvec3()) < -0.5;
            assert!(far > if down { 1.0 } else { 3.9 }, "镜头贴得太近：{far}");
        }
    }
    assert!(on > 1900, "站在环上 {on} 帧");
    assert!(lowest < CENTER.y - 69.0 && highest > CENTER.y + 69.0);
}

/// 环上的灯不在主世界里，站在上面的人仍要被照亮，离开以后就不再受它影响。
#[test]
fn lamps_on_the_ring_light_whoever_stands_there() {
    let mut on_line = Online::open();
    let skin = skinned(["base:lantern", "base:stone", "base:stone"]);
    on_line.receive(wrap().unwrap(), skin, 120.0);
    let key = on_line.key;
    on_line.game.set_ring_vacuum(key, true).unwrap();
    let lamp = on_line.game.registry().lookup("base:lantern").unwrap();
    assert!(on_line.game.registry().emission(lamp) > 10);
    on_line.enter();
    let lit = |g: &VoxelGame| {
        let me = g.figure_draw(g.own_person(false), Pose::default(), Style::Smith);
        let head = me.person.feet + (me.person.turn * Vec3::Y * 1.6).as_dvec3();
        (me.block_light, g.hand_light_at(head)[1])
    };
    // 环的光照在后台算，等它好。
    let mut body = (0, 0.0);
    let start = Instant::now();
    while start.elapsed().as_secs() < 60 {
        on_line.frame(&FrameInput::default());
        let eye = on_line.game.player().camera().eye;
        on_line.game.space_draws(eye.as_vec3(), 200.0);
        body = lit(&on_line.game);
        if on_line.game.on_space().is_some() && body.0 > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(on_line.game.on_space().is_some(), "没有站上环");
    assert!(body.0 > 150 && body.1 > 0.6, "环上的灯没照到人：{body:?}");

    on_line.game.player_mut().teleport(CENTER.as_dvec3());
    on_line.frame(&FrameInput::default());
    assert_eq!(lit(&on_line.game), (0, 0.0), "离环几十格还被它照着");
}

#[test]
fn standing_still_turns_with_the_ring_and_a_teleport_leaves_it() {
    let mut on_line = Online::open();
    let skin = skinned(["base:dirt", "base:dirt", "base:stone"]);
    on_line.receive(wrap().unwrap(), skin, 15.0);
    let key = on_line.key;
    on_line.game.set_ring_vacuum(key, true).unwrap();
    // 进入环内但不触地：不自动吸上甲板，也不授予站立。
    on_line.run(60);
    assert!(
        !on_line.game.player().body.on_ground,
        "进入区域不得自动授予站立"
    );

    on_line.enter();
    on_line.run(60);
    let (on, feet) = on_line.game.on_space().expect("应位于大环内甲板");
    assert_eq!(on, key);
    assert!(
        feet.y.abs() < 0.01 && on_line.game.player().body.on_ground,
        "{feet}"
    );
    let eye = |g: &VoxelGame| DVec3::from(g.space_camera().unwrap().0).as_vec3();
    let before = eye(&on_line.game);
    assert!(out(before) < 75.0);
    let (_, up) = on_line.game.space_view().unwrap();
    assert!(
        up.dot(inward(before)) > 0.99,
        "站在内甲板时画面上方朝环心：{up}"
    );

    // 站着不动：格子坐标不变，主世界里跟着环转，其余部分看到的眼睛也在那。
    on_line.run(300);
    let (_, still) = on_line.game.on_space().unwrap();
    assert!(still.distance(feet) < 1e-3);
    let now = eye(&on_line.game);
    assert!(now.distance(before) > 10.0);
    let seen = on_line.game.player().camera().eye;
    assert!(seen.distance(now.as_dvec3()) < 0.3);

    on_line
        .game
        .player_mut()
        .teleport(Vec3::new(0.5, 300.0, 0.5));
    on_line.run(1);
    assert!(on_line.game.on_space().is_none());
}

#[test]
fn a_far_ring_reaches_past_the_terrain_until_it_is_no_longer_listed() {
    let mut on_line = Online::open();
    assert_eq!(on_line.game.ring_landing(), None);
    let shape = RingShape::standard();
    let wrap = Wrap::new(shape.along(), shape.around()).unwrap();
    on_line.receive(
        wrap,
        |g, space| {
            let stone = g.registry().lookup("base:stone").unwrap();
            space.set(BlockPos::new(0, -1, 0), stone);
        },
        120.0,
    );
    let key = on_line.key;
    let landing = on_line.game.ring_landing().unwrap();
    on_line.game.space_draws(landing, 173.0);
    assert!(on_line.game.giant_reach(landing) > 150.0);
    // 独立的环融得比地形晚。
    assert!(on_line.game.giant_reach(landing + glam::DVec3::X * 400.0) > 400.0);

    on_line.listed = false;
    on_line.run(1);
    assert_eq!(on_line.game.ring_landing(), None);
    assert_eq!(on_line.game.space_block(key, BlockPos::new(0, -1, 0)), None);
}
