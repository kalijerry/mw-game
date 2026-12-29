//! 建造效率套件的三维线框与方向箭头生成（纯 `Cube` 列表，兼容 `wgpu` 与原生 `Metal` 双后端）。

use mw_play::{GhostPreview, MirrorAxis};
use mw_scene::scene::Cube;
use mw_world::Coord;

const COLOR_VALID: u32 = 0x52f2a8;
const COLOR_BLOCKED: u32 = 0xff5a52;
const COLOR_STACK: u32 = 0x6ce5ff;
const COLOR_ARROW: u32 = 0xffe066;
const COLOR_MIRROR_LINE: u32 = 0xffb830;
const COLOR_MIRROR_BOX: u32 = 0xc97eff;

/// 将单次朝向虚影转为细棱线框与正面方向指示箭头。
pub(super) fn ghost_cubes(preview: &GhostPreview) -> Vec<Cube> {
    let base = preview.cell.map(|v| v as f64);
    let edge_color = if preview.stacked_slab {
        COLOR_STACK
    } else if preview.valid {
        COLOR_VALID
    } else {
        COLOR_BLOCKED
    };
    let mut out = Vec::new();
    for &(lo, hi) in &preview.boxes {
        let min = [0, 1, 2].map(|i| base[i] + f64::from(lo[i]));
        let max = [0, 1, 2].map(|i| base[i] + f64::from(hi[i]));
        push_box_edges(&mut out, min, max, edge_color, 0.025, 0.65);
    }
    if let Some(dir) = preview.facing {
        let (lo, hi) = preview
            .boxes
            .first()
            .copied()
            .unwrap_or(([0.0; 3], [1.0; 3]));
        let center = [0, 1, 2].map(|i| base[i] + f64::from(lo[i] + hi[i]) * 0.5);
        push_arrow(&mut out, center, dir, COLOR_ARROW);
    }
    out
}

/// 将水平镜像对称线与镜像选区线框转为三维标记列表。
pub(super) fn mirror_cubes(
    axis: MirrorAxis,
    _src: ([Coord; 3], [Coord; 3]),
    mirrored: ([Coord; 3], [Coord; 3]),
    line_y: Coord,
    span_lo: Coord,
    span_hi: Coord,
) -> Vec<Cube> {
    let mut out = super::view::outline_cubes(mirrored.0, mirrored.1);
    for c in &mut out {
        c.color = COLOR_MIRROR_BOX;
        c.glow = 0.85;
    }
    let plane = axis.coord() as f64 + 0.5;
    let y = line_y as f64 + 0.5;
    let lo = span_lo.min(span_hi) as f64;
    let hi = span_lo.max(span_hi) as f64 + 1.0;
    let steps = ((hi - lo).clamp(0.0, 128.0) * 2.0) as u32;
    for i in 0..=steps {
        let t = lo + f64::from(i) * 0.5;
        let center = match axis {
            MirrorAxis::X(_) => [plane, y, t],
            MirrorAxis::Z(_) => [t, y, plane],
        };
        out.push(Cube {
            center,
            size: [0.06; 3],
            color: COLOR_MIRROR_LINE,
            glow: 1.0,
        });
    }
    out
}

fn push_box_edges(
    out: &mut Vec<Cube>,
    min: [f64; 3],
    max: [f64; 3],
    color: u32,
    thick: f64,
    glow: f32,
) {
    let size_of = |axis: usize, len: f64| -> [f32; 3] {
        let mut s = [thick as f32; 3];
        s[axis] = (len + thick).max(thick) as f32;
        s
    };
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let mid = (min[axis] + max[axis]) * 0.5;
        let len = (max[axis] - min[axis]).abs();
        let size = size_of(axis, len);
        for (cu, cv) in [
            (min[u], min[v]),
            (min[u], max[v]),
            (max[u], min[v]),
            (max[u], max[v]),
        ] {
            let mut center = [0.0; 3];
            center[axis] = mid;
            center[u] = cu;
            center[v] = cv;
            out.push(Cube {
                center,
                size,
                color,
                glow,
            });
        }
    }
}

fn push_arrow(out: &mut Vec<Cube>, origin: [f64; 3], dir: [i32; 3], color: u32) {
    // 主箭杆：沿朝向从中心伸出 0.48 格。
    for step in [0.16, 0.30, 0.44] {
        out.push(Cube {
            center: [0, 1, 2].map(|i| origin[i] + f64::from(dir[i]) * step),
            size: [0.055; 3],
            color,
            glow: 0.95,
        });
    }
    // 箭头两翼：在垂直于朝向的水平或侧轴上展开。
    let side = if dir[0] != 0 {
        [0, 0, 1]
    } else if dir[2] != 0 {
        [1, 0, 0]
    } else {
        [1, 0, 0]
    };
    for sign in [-1.0, 1.0] {
        out.push(Cube {
            center: [0, 1, 2]
                .map(|i| origin[i] + f64::from(dir[i]) * 0.32 + f64::from(side[i]) * 0.13 * sign),
            size: [0.05; 3],
            color,
            glow: 0.95,
        });
    }
}
