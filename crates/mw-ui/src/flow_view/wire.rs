//! 流程图矢量管线绘制：对齐设计系统 6 路色板、圆角折线转折、方向箭头与上下游高亮关系。

use std::collections::HashSet;

use super::layout::Wire;
use super::Camera;
use crate::draw::{Color, DrawList};
use crate::tokens::ThemeTokens;

/// 返回与设计系统对齐的 6 路工艺连线色板（暗/浅/经典三档均清晰可读）。
pub(super) fn wire_palette(tokens: &ThemeTokens) -> [Color; 6] {
    [
        tokens.func_danger.fg,
        tokens.accent_primary.fg,
        tokens.func_logistics.fg,
        tokens.func_process.fg,
        tokens.func_fluid.fg,
        tokens.func_vault.fg,
    ]
}

/// 收集悬停节点及其直接上下游相邻节点下标集合。
pub(super) fn hover_neighbors(wires: &[Wire], hovered: Option<usize>) -> HashSet<usize> {
    let mut set = HashSet::new();
    let Some(h) = hovered else {
        return set;
    };
    set.insert(h);
    for w in wires {
        if w.from == h || w.to == h {
            set.insert(w.from);
            set.insert(w.to);
        }
    }
    set
}

/// 将正交折线顶点做轻量倒圆角，生成流畅的工业管线路径。
fn smooth_bend_points(pts: &[[f32; 2]], radius: f32) -> Vec<[f32; 2]> {
    if pts.len() < 3 || radius <= 0.5 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 2);
    out.push(pts[0]);
    for i in 1..pts.len() - 1 {
        let (prev, curr, next) = (pts[i - 1], pts[i], pts[i + 1]);
        let (d1x, d1y) = (prev[0] - curr[0], prev[1] - curr[1]);
        let (d2x, d2y) = (next[0] - curr[0], next[1] - curr[1]);
        let len1 = (d1x * d1x + d1y * d1y).sqrt();
        let len2 = (d2x * d2x + d2y * d2y).sqrt();
        let r = radius.min(len1 * 0.45).min(len2 * 0.45);
        if r <= 0.5 {
            out.push(curr);
            continue;
        }
        let p1 = [curr[0] + d1x / len1 * r, curr[1] + d1y / len1 * r];
        let p2 = [curr[0] + d2x / len2 * r, curr[1] + d2y / len2 * r];
        let mid = [
            0.25 * p1[0] + 0.5 * curr[0] + 0.25 * p2[0],
            0.25 * p1[1] + 0.5 * curr[1] + 0.25 * p2[1],
        ];
        out.push(p1);
        out.push(mid);
        out.push(p2);
    }
    out.push(*pts.last().unwrap());
    out
}

/// 使用 [`DrawList::polyline`] 绘制带圆角转折的流程管线与末端方向箭头。
pub(super) fn draw_wire(out: &mut DrawList, c: Camera, w: &Wire, color: Color, emphasized: bool) {
    if w.points.len() < 2 {
        return;
    }
    let screen_pts: Vec<[f32; 2]> = w
        .points
        .iter()
        .map(|p| [c.x + p.0 * c.zoom, c.y + p.1 * c.zoom])
        .collect();
    let corner_r = (6.0 * c.zoom).clamp(1.0, 10.0);
    let path = smooth_bend_points(&screen_pts, corner_r);
    let width = ((if emphasized { 2.6 } else { 1.8 }) * c.zoom).clamp(1.0, 4.5);
    out.polyline(path, color, width, false);

    let end = *screen_pts.last().unwrap();
    let arrow = (5.0 * c.zoom).clamp(3.0, 9.0);
    let wing = arrow * 0.68;
    let tip = vec![
        [end[0] - arrow, end[1] - wing],
        end,
        [end[0] - arrow, end[1] + wing],
    ];
    out.polyline(tip, color, width, false);
}
