//! 从 `movement` 拆出：`swim_up_and_climb_out`、`trajectory_is_independent_of_frame_rate`、`gliding_caps_the_fall_and_lands_softly` 等。

use super::*;

#[test]
fn swim_up_and_climb_out() {
    let (mut w, c) = (GridView::flat(), PlayerConfig::default());
    w.water_box(CellVec::new(-3, 0, -3), CellVec::new(3, 2, 3));
    for y in 0..4 {
        w.block(0, y, -5);
        w.block(-1, y, -5);
        w.block(1, y, -5);
    }
    // 岸：z<=-4 处有高 3 的平台
    for x in -3..=3 {
        for z in -8..=-4 {
            for y in 0..3 {
                w.block(x, y, z);
            }
        }
    }
    let mut b = Body::new(Vec3::new(0.5, 0.2, 0.5), &c);
    run(&mut b, &w, &c, MoveInput::default(), 0.5);
    assert!(b.in_liquid);
    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    run(&mut b, &w, &c, up, 1.0);
    assert!(b.pos.y > 1.0, "rose: {:?}", b.pos);
    assert!(b.vel.length() < 6.0);
}

#[test]
fn trajectory_is_independent_of_frame_rate() {
    let w = GridView::flat();
    let end = |fps: f32| {
        let mut p = Player::new(Vec3::new(0.5, 0.0, 0.5), PlayerConfig::default());
        let input = FrameInput {
            movement: fwd(),
            ..Default::default()
        };
        let n = (fps * 2.0) as u32;
        for _ in 0..n {
            p.update(&w, &input, 1.0 / fps);
        }
        p.body.pos
    };
    let (a, b, c) = (end(30.0), end(60.0), end(144.0));
    assert!(
        (a - b).length() < 0.05 && (b - c).length() < 0.05,
        "{a:?} {b:?} {c:?}"
    );
}

#[test]
fn gliding_caps_the_fall_and_lands_softly() {
    let w = GridView::flat();
    let c = PlayerConfig {
        glide: Some((2.0, 8.0)),
        ..PlayerConfig::default()
    };
    let mut b = Body::new(Vec3::new(0.5, 10.0, 0.5), &c);
    run(&mut b, &w, &c, MoveInput::default(), 1.0);
    // 朝向 0 是 -z。
    assert!((b.vel.y + 2.0).abs() < 1e-3, "下落限到 2：{}", b.vel.y);
    assert!((b.vel.z + 8.0).abs() < 1e-3, "水平 8：{}", b.vel.z);
    let mut landing = None;
    for _ in 0..600 {
        landing = landing.or(b.step(&w, &c, 0.0, &MoveInput::default(), DT).landed);
    }
    let l = landing.expect("落地");
    assert!(l.fall < 0.1, "滑翔落地不算坠落：{}", l.fall);
}

#[test]
fn fall_from_35() {
    let c = PlayerConfig::default();
    let check = |w: &GridView, pos: glam::DVec3, h: i64, fps: f32, walk: bool| {
        let mut p = Player::new(pos, c.clone());
        let mut run_s = |mov: MoveInput, secs: f32| -> Vec<_> {
            let inp = FrameInput {
                movement: mov,
                ..Default::default()
            };
            (0..(fps * secs).round() as u32)
                .filter_map(|_| p.update(w, &inp, 1.0 / fps).report.landed)
                .collect()
        };
        if walk {
            run_s(MoveInput::default(), 1.0);
        }
        let mov = if walk { fwd() } else { MoveInput::default() };
        let hits = run_s(mov, 3.0);
        let expect_v = (2.0 * c.gravity * h as f32).sqrt();
        assert_eq!(hits.len(), 1, "walk={walk} h={h} fps={fps}: {hits:?}");
        assert!((hits[0].fall - h as f32).abs() < 0.01, "{:?}", hits[0]);
        assert!((hits[0].speed - expect_v).abs() < 1.0, "{:?}", hits[0]);
        assert!(run_s(MoveInput::default(), 1.0).is_empty(), "repeat");
        assert!(p.body.on_ground && p.body.pos.y.abs() < 1e-3);
    };
    for h in [34_i64, 35, 36] {
        let (flat, mut ledge, y) = (GridView::flat(), GridView::flat(), h as f64);
        ledge.block(5, h - 1, 5);
        for fps in [30.0, 60.0, 120.0, 144.0] {
            check(&flat, glam::DVec3::new(0.5, y, 0.5), h, fps, false);
            check(&ledge, glam::DVec3::new(5.5, y + 0.7, 5.5), h, fps, true);
        }
    }
}
