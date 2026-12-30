//! 面向 `motion_gt` 的双精度齐次近面裁剪、镂空透明度采样与透视校正顶左光栅化。

use glam::DVec4;
use mw_graphics::voxel::textures::TileSet;
use mw_scene::voxel::vertex::{self, ChunkVertex, FINE_UV_STEPS};

pub(super) struct Target<'a> {
    pub width: u32,
    pub height: u32,
    pub motion: &'a mut [[f32; 2]],
    pub depth: &'a mut [f64],
    pub tiles: &'a TileSet,
}

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub now_clip: DVec4,
    pub was_clip: DVec4,
    pub uv: [f64; 2],
    pub tile: u16,
}

pub(super) fn vertex_uv(v: &ChunkVertex) -> [f64; 2] {
    let scale = if v.flags & vertex::flags::FINE_UV != 0 {
        1.0 / f64::from(FINE_UV_STEPS)
    } else {
        1.0
    };
    [f64::from(v.u) * scale, f64::from(v.v) * scale]
}

fn lerp_vertex(a: Vertex, b: Vertex, t: f64) -> Vertex {
    Vertex {
        now_clip: a.now_clip.lerp(b.now_clip, t),
        was_clip: a.was_clip.lerp(b.was_clip, t),
        uv: [
            a.uv[0] + (b.uv[0] - a.uv[0]) * t,
            a.uv[1] + (b.uv[1] - a.uv[1]) * t,
        ],
        tile: a.tile,
    }
}

/// 用 Sutherland-Hodgman 算法将三角形裁剪至 `z >= 0`（近裁剪面以内）。
fn clip_near(tri: [Vertex; 3], out: &mut [Vertex; 4]) -> usize {
    let mut len = 0;
    for i in 0..3 {
        let cur = tri[i];
        let next = tri[(i + 1) % 3];
        let cur_in = cur.now_clip.z >= 0.0 && cur.now_clip.w > 0.0;
        let next_in = next.now_clip.z >= 0.0 && next.now_clip.w > 0.0;
        if cur_in {
            out[len] = cur;
            len += 1;
        }
        if cur_in != next_in {
            let denom = cur.now_clip.z - next.now_clip.z;
            if denom.abs() > 1e-18 {
                let t = (cur.now_clip.z / denom).clamp(0.0, 1.0);
                out[len] = lerp_vertex(cur, next, t);
                len += 1;
            }
        }
    }
    len
}

fn sample_alpha(tiles: &TileSet, tile: u16, uv: [f64; 2]) -> u8 {
    let Some(layer) = tiles.layers.get(tile as usize) else {
        return 255;
    };
    let side = tiles.size as usize;
    if side == 0 || layer.len() != side * side * 4 {
        return 255;
    }
    let fu = uv[0].rem_euclid(1.0);
    let fv = uv[1].rem_euclid(1.0);
    let tx = ((fu * side as f64) as usize).min(side - 1);
    let ty = ((fv * side as f64) as usize).min(side - 1);
    layer[(ty * side + tx) * 4 + 3]
}

#[inline]
fn s_edge(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (a[0] - b[0]) * (p[1] - a[1]) - (a[1] - b[1]) * (p[0] - a[0])
}

#[inline]
fn is_top_left(a: [f64; 2], b: [f64; 2]) -> bool {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dy < 0.0 || (dy == 0.0 && dx > 0.0)
}

fn raster_triangle(target: &mut Target<'_>, v0: Vertex, v1: Vertex, v2: Vertex, alpha_min: u8) {
    if v0.now_clip.w <= 0.0 || v1.now_clip.w <= 0.0 || v2.now_clip.w <= 0.0 {
        return;
    }
    let iw = [
        1.0 / v0.now_clip.w,
        1.0 / v1.now_clip.w,
        1.0 / v2.now_clip.w,
    ];
    let ndc = [
        [v0.now_clip.x * iw[0], v0.now_clip.y * iw[0]],
        [v1.now_clip.x * iw[1], v1.now_clip.y * iw[1]],
        [v2.now_clip.x * iw[2], v2.now_clip.y * iw[2]],
    ];
    let area_ndc = (ndc[1][0] - ndc[0][0]) * (ndc[2][1] - ndc[0][1])
        - (ndc[1][1] - ndc[0][1]) * (ndc[2][0] - ndc[0][0]);
    if area_ndc <= 0.0 {
        return;
    }

    let wf = f64::from(target.width);
    let hf = f64::from(target.height);
    let s = [
        [(ndc[0][0] * 0.5 + 0.5) * wf, (-ndc[0][1] * 0.5 + 0.5) * hf],
        [(ndc[1][0] * 0.5 + 0.5) * wf, (-ndc[1][1] * 0.5 + 0.5) * hf],
        [(ndc[2][0] * 0.5 + 0.5) * wf, (-ndc[2][1] * 0.5 + 0.5) * hf],
    ];
    let area = s_edge(s[0], s[1], s[2]);
    if area <= 1e-18 {
        return;
    }
    let min_x = s[0][0].min(s[1][0]).min(s[2][0]).floor().max(0.0) as i64;
    let max_x = s[0][0].max(s[1][0]).max(s[2][0]).ceil().min(wf - 1.0) as i64;
    let min_y = s[0][1].min(s[1][1]).min(s[2][1]).floor().max(0.0) as i64;
    let max_y = s[0][1].max(s[1][1]).max(s[2][1]).ceil().min(hf - 1.0) as i64;
    if min_x > max_x || min_y > max_y {
        return;
    }

    let z = [
        v0.now_clip.z * iw[0],
        v1.now_clip.z * iw[1],
        v2.now_clip.z * iw[2],
    ];
    let was_over_w = [
        v0.was_clip * iw[0],
        v1.was_clip * iw[1],
        v2.was_clip * iw[2],
    ];
    let u_over_w = [v0.uv[0] * iw[0], v1.uv[0] * iw[1], v2.uv[0] * iw[2]];
    let v_over_w = [v0.uv[1] * iw[0], v1.uv[1] * iw[1], v2.uv[1] * iw[2]];
    let tl = [
        is_top_left(s[1], s[2]),
        is_top_left(s[2], s[0]),
        is_top_left(s[0], s[1]),
    ];
    let inv_area = 1.0 / area;
    let w_usize = target.width as usize;

    for y in min_y..=max_y {
        let py = y as f64 + 0.5;
        let cur_ndc_y = -((py / hf) * 2.0 - 1.0);
        let row = y as usize * w_usize;
        for x in min_x..=max_x {
            let px = x as f64 + 0.5;
            let p = [px, py];
            let e = [
                s_edge(s[1], s[2], p),
                s_edge(s[2], s[0], p),
                s_edge(s[0], s[1], p),
            ];
            if !(0..3).all(|k| e[k] > 0.0 || (e[k] == 0.0 && tl[k])) {
                continue;
            }
            let (b0, b1, b2) = (e[0] * inv_area, e[1] * inv_area, e[2] * inv_area);
            let z_ndc = b0 * z[0] + b1 * z[1] + b2 * z[2];
            let idx = row + x as usize;
            if !(0.0..=1.0).contains(&z_ndc) || z_ndc >= target.depth[idx] {
                continue;
            }
            let inv_w = b0 * iw[0] + b1 * iw[1] + b2 * iw[2];
            if inv_w <= 0.0 {
                continue;
            }
            if alpha_min > 0 {
                let u = (b0 * u_over_w[0] + b1 * u_over_w[1] + b2 * u_over_w[2]) / inv_w;
                let v = (b0 * v_over_w[0] + b1 * v_over_w[1] + b2 * v_over_w[2]) / inv_w;
                if sample_alpha(target.tiles, v0.tile, [u, v]) < alpha_min {
                    continue;
                }
            }
            target.depth[idx] = z_ndc;
            let was = (was_over_w[0] * b0 + was_over_w[1] * b1 + was_over_w[2] * b2) / inv_w;
            if was.w > 0.0 {
                let cur_ndc_x = (px / wf) * 2.0 - 1.0;
                let mx = ((was.x / was.w - cur_ndc_x) * 0.5) as f32;
                let my = ((was.y / was.w - cur_ndc_y) * -0.5) as f32;
                target.motion[idx] = if mx.is_finite() && my.is_finite() {
                    [mx, my]
                } else {
                    [0.0, 0.0]
                };
            } else {
                target.motion[idx] = [0.0, 0.0];
            }
        }
    }
}

pub(super) fn draw_triangle(target: &mut Target<'_>, tri: [Vertex; 3], alpha_min: u8) {
    let mut clipped = [tri[0]; 4];
    let count = clip_near(tri, &mut clipped);
    if count >= 3 {
        for k in 1..count - 1 {
            raster_triangle(target, clipped[0], clipped[k], clipped[k + 1], alpha_min);
        }
    }
}
