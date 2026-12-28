//! 经衣橱数据和人物网格观察配饰，验证加载、关节动画和惯性在真实绘制路径上的结果。

use glam::{DVec3, Vec3};
use mw_scene::voxel::figure::{figure_meshes, Dresser, FigureBook, FigureDraw, Person, Pose};
use mw_scene::voxel::ChunkMesh;
use serde_json::json;

const DEFAULT: &str = include_str!("../../assets/packs/default/models/wardrobe.json");

fn wearing(book: &FigureBook, id: &str, person: u64) -> FigureDraw {
    let item = book.outfit(id).unwrap();
    FigureDraw {
        person: Person::standing(person, DVec3::splat(2.), 0.),
        pose: Pose::default(),
        style: item.style,
        tiles: std::array::from_fn(|i| i as u16 + 1),
        block_light: 0,
        sky_light: 255,
        held_outline: Vec::new(),
        off_outline: Vec::new(),
        model: book.get(item.style),
        outfit: Some(item.clone()),
    }
}

#[test]
fn default_accessories_animate_without_replacing_body_or_equipment() {
    let (mut book, warnings) = FigureBook::parse(include_str!(
        "../../assets/packs/default/models/players.json"
    ));
    assert!(warnings.is_empty());
    let warnings = book.add_wardrobe(DEFAULT);
    assert!(warnings.is_empty(), "{warnings:?}");
    for id in ["dawnwing", "redleaf"] {
        let mut draw = wearing(&book, id, 0);
        draw.person.armor = [Some(100); 4];
        draw.person.held = Some(mw_scene::voxel::drops::DropShape::Cube { tiles: [101; 6] });
        let mut motion = Dresser::default();
        let draws = std::slice::from_ref(&draw);
        let (mut initial, _) = motion.meshes(draws, 1, 1, 0.);
        let (_, mut later) = motion.meshes(draws, 0, 2, 0.8);
        let first = initial.remove(0).opaque.vertices;
        let second = later.remove(0).opaque.vertices;
        assert_eq!(first.len(), second.len());
        assert!(first
            .iter()
            .zip(&second)
            .any(|(a, b)| Vec3::from(a.pos).distance(b.pos.into()) > 0.01));
        draw.outfit = None;
        let body = figure_meshes(&[draw], 3).remove(0).opaque.vertices;
        assert!(first.len() > body.len());
        for tile in [100, 101] {
            let positions = |vertices: &[mw_scene::voxel::vertex::ChunkVertex]| {
                vertices
                    .iter()
                    .filter(|v| v.tile == tile)
                    .map(|v| v.pos)
                    .collect::<Vec<_>>()
            };
            assert!(!positions(&body).is_empty());
            assert_eq!(positions(&body), positions(&first));
            assert_eq!(positions(&first), positions(&second));
        }
    }
}

// 仅在末端放一个正方体。用其中心观测二次运动，无需访问求解器内部状态。
fn bob() -> FigureDraw {
    let data = json!({"models":{"bob":{
        "style":"smith", "name":"摆锤", "replace":true,
        "joints":[{"name":"cord","parent":"torso","pivot":[0,40,0],
           "spring":{"tip":[0,20,0],"frequency":2.5,"damping":0.65,"limit":25}}],
        "parts":[{"name":"weight","parent":"cord","from":[-1,19,-1],"to":[1,21,1],"texture":"glove"}]
    }}});
    let mut book = FigureBook::default();
    assert!(book.add_wardrobe(&data.to_string()).is_empty());
    wearing(&book, "bob", 0)
}

fn center(mesh: &ChunkMesh) -> Vec3 {
    let points = &mesh.opaque.vertices;
    assert_eq!(points.len(), 24);
    points.iter().map(|p| Vec3::from(p.pos)).sum::<Vec3>() / 24.
}

fn tip(motion: &mut Dresser, draw: &FigureDraw, dt: f32) -> Vec3 {
    let (meshes, _) = motion.meshes(std::slice::from_ref(draw), 1, 1, dt);
    let mesh = &meshes[0];
    let origin = DVec3::from(mesh.key.map(|c| c as f64 * 16.));
    center(mesh) - (draw.person.feet - origin).as_vec3() - Vec3::Y
}

fn trace(rate: u32, start: f64) -> Vec<Vec3> {
    let mut draw = bob();
    let mut motion = Dresser::default();
    let mut samples = Vec::new();
    for i in 0..=rate * 2 {
        let t = f64::from(i) / f64::from(rate);
        draw.person.feet.x = start + 1.6 * t.min(0.5);
        let offset = tip(&mut motion, &draw, 1. / rate as f32);
        assert!((offset.length() - 0.5).abs() < 0.0001);
        assert!(offset.angle_between(Vec3::NEG_Y).to_degrees() < 25.01);
        if i % (rate / 30) == 0 {
            samples.push(offset);
        }
    }
    assert!(samples[15].x < -0.08, "移动时摆锤没有滞后");
    assert!(samples[16..].iter().any(|v| v.x > 0.005), "急停后没有回摆");
    assert!(samples[60].distance(Vec3::NEG_Y * 0.5) < 0.001);
    samples
}

#[test]
fn stopping_swing_is_bounded_and_stable_across_frame_rates_and_distant_chunks() {
    let base = trace(30, 2.);
    for (fps, start) in [
        (60, 2.),
        (120, 2.),
        (60, 68_719_476_738.),
        (120, -68_719_476_738.),
    ] {
        let other = trace(fps, start);
        assert_eq!(other.len(), base.len());
        let max_error = base
            .iter()
            .zip(other)
            .map(|(a, b)| a.distance(b))
            .fold(0_f32, f32::max);
        assert!(max_error < 0.003, "{fps} Hz，最大误差 {max_error} 格");
    }
}

#[test]
fn turn_or_teleport_never_stretches_the_spring() {
    let mut draw = bob();
    let mut motion = Dresser::default();
    let dt = 1. / 60.;
    let _ = tip(&mut motion, &draw, dt);
    draw.person.feet.x += 0.8;
    let deflected = tip(&mut motion, &draw, dt);
    assert!((deflected.angle_between(Vec3::NEG_Y).to_degrees() - 25.).abs() < 0.01);
    draw.person.feet.x -= 50.;
    let rest = Vec3::NEG_Y * 0.5;
    assert!(tip(&mut motion, &draw, dt).abs_diff_eq(rest, 1e-5));
    draw.person.turn = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    // 绕脚底翻转 90°，关节和垂直静止方向都随之转过来。
    let offset = tip(&mut motion, &draw, dt) + Vec3::Y - draw.person.turn * Vec3::Y;
    assert!((offset.length() - 0.5).abs() < 1e-4);
    assert!(offset.angle_between(Vec3::X).to_degrees() < 25.01);
    // tip 以原关节为原点。换回脚底坐标后，静止末端 (0, 0.5, 0) 绕 Z 正转至 (-0.5, 0, 0)。
    let settled = tip(&mut motion, &draw, 1.) + Vec3::Y;
    assert!(settled.abs_diff_eq(Vec3::NEG_X * 0.5, 1e-5));
}

#[test]
fn shared_models_keep_independent_state_across_camera_changes_and_forget_departures() {
    let mut left = bob();
    let mut right = left.clone();
    right.person.id = 17;
    let mut motion = Dresser::default();
    let dt = 1. / 60.;
    motion.meshes(&[left.clone(), right.clone()], 1, 1, dt);
    left.person.feet.x -= 0.12;
    right.person.feet.x += 0.12;
    let (seen, hidden) = motion.meshes(&[right.clone(), left.clone()], 1, 2, dt);
    assert!(center(&seen[0]).x < 2.04);
    assert!(center(&hidden[0]).x > 1.96);
    motion.meshes(&[], 0, 3, dt);
    assert!(tip(&mut motion, &left, dt).abs_diff_eq(Vec3::NEG_Y * 0.5, 1e-5));
    left.person.feet.x -= 0.1;
    assert!(tip(&mut motion, &left, dt).x > 0.04);
    left.outfit = bob().outfit;
    assert!(tip(&mut motion, &left, dt).abs_diff_eq(Vec3::NEG_Y * 0.5, 1e-5));
}

#[test]
fn parent_rotation_moves_child_pivot_and_closes_the_loop() {
    let data = json!({"models":{"flag":{
        "style":"smith", "name":"风旗", "replace":true,
        "joints":[{"name":"pole","parent":"hips","pivot":[0,40,0],
                    "keys":[[0,0,0,0],[1,0,0,90],[2,0,0,0]]},
                  {"name":"end","parent":"pole","pivot":[0,60,0],
                    "keys":[[0,0,0,-90]]}],
        "parts":[{"name":"weight","parent":"end","from":[-1,79,-1],"to":[1,81,1],"texture":"lens"}]
    }}});
    let mut book = FigureBook::default();
    assert!(book.add_wardrobe(&data.to_string()).is_empty());
    let draw = wearing(&book, "flag", 0);
    let mut motion = Dresser::default();
    let initial = tip(&mut motion, &draw, 0.);
    assert!(initial.abs_diff_eq(Vec3::new(0.5, 0.5, 0.), 1e-5));
    assert!(tip(&mut motion, &draw, 0.5).abs_diff_eq(Vec3::Y * 0.5_f32.sqrt(), 1e-5));
    assert!(tip(&mut motion, &draw, 0.5).abs_diff_eq(Vec3::new(-0.5, 0.5, 0.), 1e-5));
    assert!(tip(&mut motion, &draw, 1.).abs_diff_eq(initial, 1e-5));
}
