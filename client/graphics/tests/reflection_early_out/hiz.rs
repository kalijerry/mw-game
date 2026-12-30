//! 跨段模型采用线性视深，直接遍历块内原像素作为最小深度的独立参考。
use super::model::{clamp_px, project, Buffer, Config, RayIn, SEEK_FAR};
use super::{base_cfg, base_ray, px, run_mirrored, solid_buffer};

fn nearest(buf: &Buffer, p: [i32; 2], side: i32) -> f32 {
    let [x, y] = p.map(|v| v / side * side);
    let mut z = f32::INFINITY;
    for row in y..(y + side).min(buf.h) {
        for col in x..(x + side).min(buf.w) {
            z = z.min(buf.at([col, row]).depth);
        }
    }
    z
}

pub(super) fn can_skip(buf: &Buffer, cfg: &Config, r: &RayIn, k: i32, limit: f32) -> bool {
    let step = |i: i32| {
        let t = (i as f32 + 0.7) / cfg.seek_steps as f32;
        0.06 + SEEK_FAR * t * t
    };
    if k == 0
        || k % 4 != 0
        || cfg.planar_z != 0.0
        || k + 3 >= cfg.seek_steps
        || step(k + 3) >= limit
    {
        return false;
    }
    let a = project(r, step(k));
    let b = project(r, step(k + 3));
    let slack = 1e-5 * (r.from_z.abs() + step(k + 3));
    if a[2].min(b[2]) <= 0.05 + slack {
        return false;
    }
    let (mut lo, mut hi) = ([0.0; 2], [0.0; 2]);
    for (axis, size) in [buf.w as f32, buf.h as f32].into_iter().enumerate() {
        lo[axis] = a[axis].min(b[axis]) - 1.0 / size;
        hi[axis] = a[axis].max(b[axis]) + 1.0 / size;
        if lo[axis] <= 0.0 || hi[axis] >= 1.0 {
            return false;
        }
    }
    let p = clamp_px(buf, lo);
    let q = clamp_px(buf, hi);
    for side in [4, 16] {
        if p.map(|v| v / side) == q.map(|v| v / side) {
            return a[2].max(b[2]) + slack < nearest(buf, p, side);
        }
    }
    false
}

fn scene(w: i32, h: i32, thin: i32) -> Buffer {
    solid_buffer(w, h, |x, y| {
        let z = if x == thin && y == h - 1 {
            1.0
        } else if x == thin {
            2.2
        } else if x > 74 {
            12.0
        } else {
            80.0
        };
        px(
            z,
            [0.8, 0.1, 0.0, 0.0],
            0.1,
            [0.3, 0.6, 0.3],
            [0.3, 0.0, 0.0, 0.8],
            false,
        )
    })
}

#[test]
fn last_row_and_column_contribute_to_both_levels() {
    for (w, h) in [(1, 1), (3, 17), (17, 3), (129, 65), (131, 73)] {
        let buf = scene(w, h, w - 1);
        for side in [4, 16] {
            let p = [w - 1, h - 1];
            let mut padded = f32::INFINITY;
            let [left, top] = p.map(|v| v / side * side);
            for y in top..top + side {
                for x in left..left + side {
                    let sample = buf.at([x.min(w - 1), y.min(h - 1)]);
                    padded = padded.min(sample.depth);
                }
            }
            assert_eq!(nearest(&buf, p, side), 1.0);
            assert_eq!(padded, nearest(&buf, p, side));
        }
    }
}

#[test]
fn skipping_preserves_thin_hits_grazing_wet_ground_and_mover_limit() {
    let mut skipped = 0;
    for thin in 60..80 {
        let buf = scene(131, 73, thin);
        for seek_steps in [18, 36] {
            for dir_z in [-0.2, 0.01, 1.0] {
                for limit in [None, Some(0.25), Some(2.6), Some(12.0)] {
                    for soaked_ground in [0.0, 1.0] {
                        let cfg = Config {
                            seek_steps,
                            soaked_ground,
                            has_movers: limit.is_some(),
                            mover_hit_t: limit,
                            mover_brushed: true,
                            ..base_cfg()
                        };
                        let ray = RayIn {
                            rough: 0.28,
                            dir_z,
                            screen_u: 0.46,
                            screen_du: 0.009,
                            ..base_ray()
                        };
                        let expected = run_mirrored(&buf, &cfg, &ray, true);
                        let actual = run_mirrored(&buf, &Config { hiz: true, ..cfg }, &ray, true);
                        assert_eq!(
                            expected.color.map(f32::to_bits),
                            actual.color.map(f32::to_bits),
                            "{cfg:?} {ray:?} thin={thin}"
                        );
                        assert_eq!(expected.mirror_wary.to_bits(), actual.mirror_wary.to_bits());
                        skipped += actual.counts.skipped;
                    }
                }
            }
        }
    }
    assert!(skipped > 0);
}

#[test]
fn validate_depth_reduction() {
    let source = include_str!("../../src/voxel/shaders/reflection_depth.wgsl");
    let module =
        super::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    super::Validator::new(super::ValidationFlags::all(), super::Capabilities::all())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
}
