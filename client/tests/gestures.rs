//! 用真实步态和手势记录两种帧率。指定 MW_GESTURE_CAPTURE 时保留每帧的角度，单位为弧度。
use glam::Vec3;
use mw_scene::voxel::drops::DropShape;
use mw_scene::voxel::figure::{Gesture, GestureLayer, Person, Pose, Walkers};
use std::fmt::Write;

fn arm(p: Pose) -> Vec3 {
    Vec3::new(p.shoulder[0], p.spread[0], p.elbow[0])
}

fn held() -> DropShape {
    DropShape::Cube { tiles: [101; 6] }
}

// 录制脚本以 30 Hz 刻度描述时刻，在相同游戏时间切换动作，跨帧率对齐。
fn record(hz: usize) -> Vec<Vec3> {
    let mut walk = Walkers::default();
    let mut plain = Walkers::default();
    let mut layer = GestureLayer::default();
    let mut person = Person::standing(0, Vec3::ZERO, 0.);
    let mut trace = String::from(
        "seconds,event,held,shoulder,spread,elbow,base_shoulder,base_spread,base_elbow,hip_l,hip_r,knee_l,knee_r,shoulder_r,spread_r,elbow_r,lean,drop,head_pitch\n",
    );
    let mut samples = Vec::new();
    let step = hz / 30;
    for frame in 0..=220 * step {
        // update(dt) 积分上一帧到本帧的输入。用区间起点发出命令，避免快慢帧提前量不同。
        let at = frame.saturating_sub(1) / step;
        let seconds = frame as f32 / hz as f32;
        let dt = if frame == 0 { 0. } else { 1. / hz as f32 };
        if at >= 54 {
            person.held = Some(held());
            person.pace = Some(4.);
        }
        person.acting = (123..128).contains(&at);
        person.eating = (150..160).contains(&at);
        person.draw = if (182..188).contains(&at) { 0.7 } else { 0. };
        let base = plain.update(dt, &[person])[0];
        let mut event = "";
        if frame > 0 && (frame - 1) % step == 0 {
            let clip = match at {
                0 | 87 | 110 | 169 => Some(Gesture::Wave),
                60 | 140 => Some(Gesture::Point),
                75 | 196 => Some(Gesture::Halt),
                _ => None,
            };
            if clip.is_some() || at == 94 {
                layer.select(clip);
                event = match clip {
                    Some(Gesture::Wave) => "wave",
                    Some(Gesture::Point) => "point",
                    Some(Gesture::Halt) => "halt",
                    None => "cancel",
                };
            }
        }
        let gesture = if (207..210).contains(&at) {
            layer.clear();
            event = "hidden";
            None
        } else {
            if person.acting {
                event = "attack";
            } else if person.eating {
                event = "eat";
            } else if person.draw > 0. {
                event = "draw";
            }
            Some((0, &mut layer))
        };
        let pose = walk.update_with_gesture(dt, &[person], gesture)[0];
        let mut expected = base;
        expected.shoulder[0] = pose.shoulder[0];
        expected.spread[0] = pose.spread[0];
        expected.elbow[0] = pose.elbow[0];
        assert_eq!(pose, expected, "手势只能影响空闲的左臂");
        // 右臂和躯干在攻击和进食的首帧就接管。空闲的左臂收回，弓弦拉起即由双手接管。
        if matches!(at, 50..=59 | 103..=109 | 131..=139 | 158..=168 | 183..=195 | 207..) {
            assert_eq!(pose, base, "第 {frame} 帧还有手势残留");
        }
        if matches!(at, 123 | 150) {
            let last = samples.last().unwrap();
            assert!(arm(pose).distance(*last) < 0.5, "打断时左臂跳变");
        }
        let [x, y, z] = arm(pose).to_array();
        let [a, b, c] = arm(base).to_array();
        let [l, r] = pose.hip;
        let [k, j] = pose.knee;
        let holding = person.held.is_some();
        let (right, out, bend) = (pose.shoulder[1], pose.spread[1], pose.elbow[1]);
        let (lean, drop, head) = (pose.lean, pose.drop, pose.head[1]);
        writeln!(
            trace,
            "{seconds},{event},{holding},{x},{y},{z},{a},{b},{c},{l},{r},{k},{j},{right},{out},{bend},{lean},{drop},{head}"
        )
        .unwrap();
        if frame % step == 0 {
            samples.push(arm(pose));
        }
    }
    if let Some(path) = std::env::var_os("MW_GESTURE_CAPTURE") {
        let dir = std::path::PathBuf::from(path);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("gestures-{hz}.csv")), trace).unwrap();
    }
    samples
}

#[test]
fn gesture_changes_preserve_gait_and_give_way_to_real_actions_at_both_rates() {
    let slow = record(30);
    let fast = record(120);
    for track in [&slow, &fast] {
        assert!(track[10].x > 2. && (track[10].y - track[18].y).abs() > 0.45);
        assert!(track[72].x > 1.45 && track[72].z < 0.1);
        assert!(track[85].z > 1.7);
    }
    for (i, (a, b)) in slow.iter().zip(&fast).enumerate() {
        assert!(a.distance(*b) < 0.06, "第 {i} 个采样偏差过大 {a:?} {b:?}");
    }
}

#[test]
fn replacing_a_wave_takes_over_its_angle_and_angular_velocity() {
    let person = Person::standing(0, Vec3::ZERO, 0.);
    let mut layer = GestureLayer::default();
    layer.select(Some(Gesture::Wave));
    let mut walk = Walkers::default();
    let mut advance = |layer: &mut GestureLayer, dt| {
        arm(walk.update_with_gesture(dt, &[person], Some((0, layer)))[0])
    };
    for _ in 0..30 {
        advance(&mut layer, 1. / 60.);
    }
    let a = advance(&mut layer, 1. / 60.);
    let b = advance(&mut layer, 1. / 60.);
    let speed = (b - a) * 60.;
    assert!(speed.length() > 1.);
    layer.select(Some(Gesture::Point));
    assert_eq!(advance(&mut layer, 0.), b);
    let dt = 0.0001;
    let next = advance(&mut layer, dt);
    assert!(((next - b) / dt).distance(speed) < 0.05);
}

#[test]
fn waving_changes_the_mesh_without_moving_the_held_block() {
    use mw_scene::voxel::figure::{figure_meshes, FigureDraw, Style, TILE_NAMES};

    let mut person = Person::standing(0, Vec3::splat(2.), 0.);
    person.held = Some(held());
    person.pace = Some(4.);
    let vertices = |pose| {
        let draw = FigureDraw {
            person,
            pose,
            style: Style::Smith,
            tiles: [1; TILE_NAMES.len()],
            block_light: 0,
            sky_light: 255,
            held_outline: Vec::new(),
            off_outline: Vec::new(),
            model: None,
            outfit: None,
        };
        figure_meshes(&[draw], 0).remove(0).opaque.vertices
    };
    let mut walk = Walkers::default();
    let mut plain = Walkers::default();
    let mut layer = GestureLayer::default();
    layer.select(Some(Gesture::Wave));
    let mut base = Pose::default();
    let mut waving = base;
    for _ in 0..30 {
        base = plain.update(1. / 60., &[person])[0];
        waving = walk.update_with_gesture(1. / 60., &[person], Some((0, &mut layer)))[0];
    }
    let plain = vertices(base);
    let moved = vertices(waving);
    assert_eq!(plain.len(), moved.len());
    assert!(plain.iter().any(|v| v.tile == 101));
    assert!(plain.iter().zip(&moved).any(|(a, b)| a.pos != b.pos));
    for (a, b) in plain.iter().zip(&moved).filter(|(a, _)| a.tile == 101) {
        assert_eq!((a.tile, a.pos), (b.tile, b.pos));
    }
}

#[test]
fn losing_one_actor_discards_their_gesture_without_animating_a_peer() {
    let me = Person::standing(0, Vec3::ZERO, 0.);
    let peer = Person::standing(7, Vec3::X, 1.);
    let mut walk = Walkers::default();
    let mut plain = Walkers::default();
    let mut layer = GestureLayer::default();
    layer.select(Some(Gesture::Halt));
    for frame in 0..30 {
        let people = [peer, me];
        let count = if frame == 12 { 1 } else { 2 };
        let visible = &people[..count];
        let pose = walk.update_with_gesture(1. / 30., visible, Some((me.id, &mut layer)));
        let base = plain.update(1. / 30., visible);
        assert_eq!(pose[0], base[0]);
        if frame == 10 {
            assert_ne!(pose[1], base[1]);
        }
        if frame >= 12 {
            assert_eq!(pose, base);
        }
    }
}
