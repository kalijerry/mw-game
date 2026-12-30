//! 无抖动高清 `motion_gt` 的几何与语义测试：静止零抖动、已知位移、前景遮挡分离、跳切失效与风动。

use super::*;
use glam::Vec3;
use mw_scene::voxel::{
    vertex::{flags, ChunkVertex},
    MeshPart,
};

fn solid_tiles() -> TileSet {
    TileSet {
        size: 2,
        layers: vec![vec![255u8; 16], vec![255u8; 16]],
        surfaces: vec![],
    }
}

fn cutout_tiles() -> TileSet {
    let px = |a| [255u8, 255, 255, a];
    let layer = [px(255), px(0), px(255), px(0)].into_iter().flatten();
    TileSet {
        size: 2,
        layers: vec![vec![255u8; 16], layer.collect()],
        surfaces: vec![],
    }
}

fn quad(z: f32, x: [f32; 2], y: [f32; 2], tile: u16, f: u8) -> ChunkMesh {
    let v = |px, py, u, vv| ChunkVertex {
        pos: [px, py, z],
        normal: 4,
        u,
        v: vv,
        tile,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: f,
    };
    ChunkMesh {
        key: [0, 0, 0],
        revision: 1,
        opaque: MeshPart {
            vertices: vec![
                v(x[0], y[0], 0, 0),
                v(x[1], y[0], 1, 0),
                v(x[1], y[1], 1, 1),
                v(x[0], y[1], 0, 1),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        },
        ..Default::default()
    }
}

fn cam(eye: DVec3, seconds: f32, reset: bool) -> CameraView {
    CameraView {
        eye,
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        fovy: 90_f32.to_radians(),
        near: 0.1,
        far: 100.0,
        seconds,
        reset,
    }
}

fn px(raw: &[u8], w: u32, x: u32, y: u32) -> [f32; 2] {
    let i = ((y * w + x) * 4) as usize;
    [
        f16::from_le_bytes([raw[i], raw[i + 1]]).to_f32(),
        f16::from_le_bytes([raw[i + 2], raw[i + 3]]).to_f32(),
    ]
}

fn project_uv(view: &CameraView, display: [u32; 2], world: DVec3) -> [f64; 2] {
    let clip = view.relative(display) * (world - view.eye).extend(1.0);
    [(clip.x / clip.w + 1.0) * 0.5, (1.0 - clip.y / clip.w) * 0.5]
}

#[test]
fn first_frame_and_camera_cut_are_invalid_and_finite_zero() {
    let (d, t) = ([16, 16], solid_tiles());
    let wall = [quad(-4.0, [-8.0, 8.0], [-8.0, 8.0], 1, 0)];
    let c0 = cam(DVec3::ZERO, 0.0, true);
    let first = render_frame(d, &wall, &[], &[], &t, &c0, None).unwrap();
    assert!(!first.valid && first.cut);
    assert_eq!(first.invalid_reason, Some("first_frame"));
    assert_eq!(first.bytes.len(), 16 * 16 * 4);
    assert!(first.bytes.iter().all(|&b| b == 0));

    let c_jump = cam(DVec3::new(CUT_DISTANCE + 0.1, 0.0, 0.0), 0.016, false);
    let jump = render_frame(d, &wall, &[], &[], &t, &c_jump, Some(&c0)).unwrap();
    assert!(!jump.valid && jump.cut);
    assert_eq!(jump.invalid_reason, Some("camera_cut"));
    assert!(jump.bytes.iter().all(|&b| b == 0));

    let c_reset = cam(DVec3::new(0.1, 0.0, 0.0), 0.016, true);
    let reset = render_frame(d, &wall, &[], &[], &t, &c_reset, Some(&c0)).unwrap();
    assert!(!reset.valid && reset.invalid_reason == Some("first_frame"));
}

#[test]
fn stationary_scene_has_exact_zero_motion_without_jitter_residual() {
    let (d, t) = ([32, 24], solid_tiles());
    let wall = [quad(-4.0, [-8.0, 8.0], [-8.0, 8.0], 1, 0)];
    let (c0, c1) = (
        cam(DVec3::ZERO, 0.0, true),
        cam(DVec3::ZERO, 1.0 / 60.0, false),
    );
    let out = render_frame(d, &wall, &[], &[], &t, &c1, Some(&c0)).unwrap();
    assert!(out.valid && !out.cut && out.invalid_reason.is_none());
    for y in 0..d[1] {
        for x in 0..d[0] {
            assert_eq!(px(&out.bytes, d[0], x, y), [0.0, 0.0]);
        }
    }
}

#[test]
fn known_camera_shift_matches_sign_unit_and_reprojection() {
    let (d, t) = ([64, 64], solid_tiles());
    let wall = [quad(-4.0, [-10.0, 10.0], [-10.0, 10.0], 1, 0)];
    let c0 = cam(DVec3::ZERO, 0.0, true);
    let c1 = cam(DVec3::new(0.5, -0.25, 0.0), 1.0 / 60.0, false);
    let out = render_frame(d, &wall, &[], &[], &t, &c1, Some(&c0)).unwrap();
    let got = px(&out.bytes, d[0], 32, 32);
    let world = DVec3::new(
        c1.eye.x + ((32.5 / 64.0) * 2.0 - 1.0) * 4.0,
        c1.eye.y - ((32.5 / 64.0) * 2.0 - 1.0) * 4.0,
        -4.0,
    );
    let (uv0, uv1) = (project_uv(&c0, d, world), project_uv(&c1, d, world));
    let exp = [(uv0[0] - uv1[0]) as f32, (uv0[1] - uv1[1]) as f32];
    // 相机右移 +0.5、下移 -0.25 格：静态点上一帧在右侧（+x）且更下方（+y）。
    assert!(got[0] > 0.0 && got[1] > 0.0, "{got:?}");
    assert!((got[0] - exp[0]).abs() < 1e-3 && (got[1] - exp[1]).abs() < 1e-3);
}

#[test]
fn moving_foreground_rod_separates_cleanly_from_static_background() {
    let (d, t) = ([64, 64], solid_tiles());
    let wall = [quad(-8.0, [-20.0, 20.0], [-20.0, 20.0], 1, 0)];
    // z=-2、90 度 FOV 时视野宽 4 格；细杆宽 0.125 格（约 2 像素）。
    let prev = [quad(-2.0, [-0.5625, -0.4375], [-1.0, 1.0], 1, 0)];
    let now = [quad(-2.0, [-0.0625, 0.0625], [-1.0, 1.0], 1, 0)];
    let (c0, c1) = (
        cam(DVec3::ZERO, 0.0, true),
        cam(DVec3::ZERO, 1.0 / 60.0, false),
    );
    let out = render_frame(d, &wall, &now, &prev, &t, &c1, Some(&c0)).unwrap();
    let exp_x = -0.5_f32 / 4.0;
    for x in [31, 32] {
        let got = px(&out.bytes, d[0], x, 32);
        assert!(
            (got[0] - exp_x).abs() < 1e-3 && got[1].abs() < 1e-4,
            "{got:?}"
        );
    }
    for x in [29, 30, 33, 34] {
        assert_eq!(px(&out.bytes, d[0], x, 32), [0.0, 0.0]);
    }
    // 超过 LEAP_DISTANCE 的瞬移放弃物体速度。
    let far = [quad(-2.0, [-5.0625, -4.9375], [-1.0, 1.0], 1, 0)];
    let leaped = render_frame(d, &wall, &now, &far, &t, &c1, Some(&c0)).unwrap();
    assert_eq!(px(&leaped.bytes, d[0], 31, 32), [0.0, 0.0]);
}

#[test]
fn cutout_alpha_and_depth_occlusion_match_visible_surface() {
    let d = [32, 32];
    let wall = [quad(-8.0, [-20.0, 20.0], [-20.0, 20.0], 0, 0)];
    let prev = [quad(-2.0, [-1.5, 0.5], [-1.0, 1.0], 1, 0)];
    let now = [quad(-2.0, [-1.0, 1.0], [-1.0, 1.0], 1, 0)];
    let (c0, c1) = (
        cam(DVec3::ZERO, 0.0, true),
        cam(DVec3::ZERO, 1.0 / 60.0, false),
    );
    let out = render_frame(d, &wall, &now, &prev, &cutout_tiles(), &c1, Some(&c0)).unwrap();
    assert!(px(&out.bytes, d[0], 12, 16)[0] < -0.1);
    assert_eq!(px(&out.bytes, d[0], 20, 16), [0.0, 0.0]);

    let blocker = [quad(-1.0, [-5.0, 5.0], [-5.0, 5.0], 0, 0)];
    let hidden = render_frame(d, &blocker, &now, &prev, &solid_tiles(), &c1, Some(&c0)).unwrap();
    assert_eq!(px(&hidden.bytes, d[0], 12, 16), [0.0, 0.0]);
}

#[test]
fn swaying_vertex_uses_world_period_and_produces_nonzero_motion() {
    let (d, t) = ([32, 32], solid_tiles());
    let mut leaf = quad(-2.0, [-18.0, -14.0], [-2.0, 2.0], 1, flags::SWAY);
    leaf.key = [1, 0, 0];
    let (c0, c1) = (cam(DVec3::ZERO, 0.0, true), cam(DVec3::ZERO, 0.25, false));
    let out = render_frame(d, &[leaf], &[], &[], &t, &c1, Some(&c0)).unwrap();
    let mid = px(&out.bytes, d[0], 16, 16);
    assert!(mid[0].abs() > 5e-5 && mid[1].abs() > 1e-6, "{mid:?}");

    let wrap = |p: DVec3| {
        Vec3::new(
            p.x.rem_euclid(4096.0) as f32,
            p.y as f32,
            p.z.rem_euclid(4096.0) as f32,
        )
    };
    let (wa, wb) = (
        wrap(DVec3::new(1.2, 3.4, 5.6)),
        wrap(DVec3::new(1.2 + 4096.0, 3.4, 5.6)),
    );
    assert!(((swung(wa, 0.25) - wa) - (swung(wb, 0.25) - wb)).length() < 1e-6);
}
