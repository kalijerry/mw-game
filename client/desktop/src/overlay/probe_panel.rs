//! F6 开发者探针面板：统一 E1 外框、帧时间曲线（16.7/33.3ms 标尺）、分段耗时与硬件信息。
//!
//! 淘汰硬编码 `y = 250.0`，改为经 `Stage` 动态锚定在右上角仪表组下方；矮屏自动收窄或左移防裁切。

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, HudPalette};
use super::Overlay;
use crate::probe::PanelData;
use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::{tr, tr_args};

const WIDTH: f32 = 352.;
const COMPACT_WIDTH: f32 = 248.;
const GRAPH_H: f32 = 64.;
const GRAPH_MAX_MS: f32 = 50.;

fn level_color(ms: f32, pal: &HudPalette) -> Color32 {
    if ms <= 17. {
        pal.logistics
    } else if ms <= 34. {
        pal.power
    } else {
        pal.danger
    }
}

fn pass_name(name: &str) -> String {
    let key = format!("desk.probe.pass.{}", name.replace(' ', "_"));
    let text = tr(&key);
    if text == key {
        name.to_owned()
    } else {
        text
    }
}

/// 计算右上仪表组最底缘 `bottom` 与最小左缘 `left`，用于动态锚定探针面板。
fn top_right_anchor(stage: &Stage, screen: Rect) -> (f32, f32) {
    let mut bottom = 12.0_f32;
    let mut left = screen.right() - 12.0;
    for e in stage.entries() {
        if matches!(e.id, "minimap" | "coords" | "clock" | "net_badge") {
            bottom = bottom.max(e.rect.bottom() + 6.0);
            left = left.min(e.rect.x);
        }
    }
    (bottom, left)
}

/// 计算探针面板防撞与矮屏收窄后的目标矩形（测试可直接调用）。
pub(super) fn probe_rect(stage: &mut Stage, card_h: f32, want_w: f32) -> Rect {
    let screen = from_layout(stage.screen());
    let (below_y, group_left) = top_right_anchor(stage, screen);
    let compact = screen.height() < 560.0 || screen.width() < 760.0;
    let w = (if compact {
        want_w.min(COMPACT_WIDTH)
    } else {
        want_w
    })
    .min((screen.width() - 24.0).max(120.0));
    let h = card_h.min((screen.height() - 24.0).max(40.0));
    let right_edge = (screen.right() - 12.0).max(12.0 + w);
    let clear_of_all = |r: Rect| {
        r.left() >= screen.left()
            && r.top() >= screen.top()
            && r.right() <= screen.right()
            && r.bottom() <= screen.bottom()
            && stage
                .entries()
                .iter()
                .all(|e| !r.intersects(from_layout(e.rect)))
    };

    // 1. 优先放在右上仪表组下方；2. 若冲突或放不下，左移到仪表组左侧避开顶部居中卡；
    // 3. 极矮/极窄屏（如 640×360 同时打开全部浮层）收窄至居中卡右侧、收高至触屏按钮上方。
    let right_slot = Rect::from_min_size(Pos2::new(right_edge - w, below_y), egui::vec2(w, h));
    let left_slot = Rect::from_min_size(
        Pos2::new((group_left - 8.0 - w).max(12.0), 12.0),
        egui::vec2(w, h),
    );
    let want = if clear_of_all(right_slot) {
        right_slot
    } else if clear_of_all(left_slot) {
        left_slot
    } else {
        let center_right = stage
            .entries()
            .iter()
            .filter(|e| matches!(e.id, "look_card" | "elite_bar" | "peek"))
            .map(|e| e.rect.right())
            .fold(0.0_f32, f32::max);
        let nx = (center_right + 6.0).max(12.0);
        let nw = (right_edge - nx).clamp(80.0, w);
        let max_bottom = stage
            .entries()
            .iter()
            .filter(|e| {
                e.id.starts_with("touch_")
                    && e.rect.x < nx + nw
                    && e.rect.right() > nx
                    && e.rect.y > below_y
            })
            .map(|e| e.rect.y - 4.0)
            .fold(screen.bottom() - 12.0, f32::min);
        let nh = h.min((max_bottom - below_y).max(24.0));
        Rect::from_min_size(Pos2::new(nx, below_y), egui::vec2(nw, nh))
    };
    from_layout(stage.place("probe_panel", Layer::Info, to_layout(want), Shift::Left))
}

impl Overlay {
    pub(super) fn draw_probe(&self, p: &Painter, stage: &mut Stage, pal: &HudPalette) {
        let Some(d) = crate::probe::panel() else {
            let text = tr("desk.probe.off");
            let g = p.layout_no_wrap(text, mono_font(12.0), pal.power);
            let w = g.size().x + 16.0;
            let h = g.size().y + 8.0;
            let card = probe_rect(stage, h, w);
            paint_hud_panel(p, card, pal, pal.r1, Some(pal.power));
            p.galley(Pos2::new(card.left() + 8.0, card.top() + 4.0), g, pal.power);
            return;
        };
        let s = &d.stats;
        let mut rows: Vec<(String, Color32, f32)> = Vec::new();
        rows.push((
            tr_args(
                "desk.probe.head",
                &[
                    ("fps", &format!("{:.0}", s.fps)),
                    ("low", &format!("{:.0}", s.low1_fps)),
                    ("p50", &format!("{:.1}", s.p50_ms)),
                    ("p99", &format!("{:.1}", s.p99_ms)),
                    ("max", &format!("{:.1}", s.max_ms)),
                ],
            ),
            pal.text_primary,
            11.5,
        ));
        let mut tail: Vec<(String, Color32, f32)> = Vec::new();
        if let Some(g) = d.gpu_ms {
            tail.push((
                tr_args("desk.probe.gpu", &[("ms", &format!("{g:.2}"))]),
                pal.fluid,
                11.5,
            ));
        }
        for part in d.gpu_passes.chunks(3) {
            let t = part
                .iter()
                .map(|(name, ms)| format!("{} {ms:.2}", pass_name(name)))
                .collect::<Vec<_>>()
                .join(" · ");
            tail.push((t, pal.fluid, 11.0));
        }
        for r in d.spans.iter().take(6) {
            tail.push((
                tr_args(
                    "desk.probe.span",
                    &[
                        ("name", &format!("{:<8}", r.name)),
                        ("avg", &format!("{:5.2}", r.avg_ms)),
                        ("share", &format!("{:3.0}", r.share * 100.)),
                        ("max", &format!("{:.1}", r.max_ms)),
                    ],
                ),
                pal.text_primary,
                11.0,
            ));
        }
        for t in d.threads.iter().take(4) {
            tail.push((
                tr_args(
                    "desk.probe.thread",
                    &[
                        ("name", &format!("{:<16}", t.name)),
                        ("cpu", &format!("{:5.1}", t.cpu_percent)),
                    ],
                ),
                pal.text_secondary,
                11.0,
            ));
        }
        for l in d.hardware.iter().take(2) {
            tail.push((l.clone(), pal.text_disabled, 10.5));
        }

        let pad = 8.0;
        let line_h = 14.5;
        let total_h = pad * 2.0 + line_h + GRAPH_H + 8.0 + tail.len() as f32 * line_h;
        let card = probe_rect(stage, total_h, WIDTH);
        paint_hud_panel(p, card, pal, pal.r1, Some(pal.process));

        let clip = p.with_clip_rect(card.shrink(2.0));
        let mut y = card.top() + pad;
        let (head_txt, head_c, head_sz) = &rows[0];
        clip.text(
            Pos2::new(card.left() + pad, y),
            Align2::LEFT_TOP,
            head_txt,
            mono_font(*head_sz),
            *head_c,
        );
        y += line_h + 2.0;
        let graph_w = (card.width() - pad * 2.0).max(40.0);
        y = graph(&clip, Pos2::new(card.left() + pad, y), graph_w, &d, pal) + 6.0;
        for (txt, color, sz) in tail {
            clip.text(
                Pos2::new(card.left() + pad, y),
                Align2::LEFT_TOP,
                txt,
                mono_font(sz),
                color,
            );
            y += line_h;
        }
    }
}

/// 帧时间曲线（含 16.7ms / 33.3ms 等宽标尺线与三色性能线）。
fn graph(p: &Painter, at: Pos2, width: f32, d: &PanelData, pal: &HudPalette) -> f32 {
    let rect = Rect::from_min_size(at, egui::vec2(width, GRAPH_H));
    p.rect_filled(rect, pal.r1, pal.surface_recessed);
    p.rect_stroke(
        rect,
        pal.r1,
        Stroke::new(1.0, pal.border_subtle),
        StrokeKind::Inside,
    );
    let y_of = |ms: f32| rect.bottom() - (ms.min(GRAPH_MAX_MS) / GRAPH_MAX_MS) * GRAPH_H;
    for ms in [16.7_f32, 33.3_f32] {
        let y = y_of(ms);
        p.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, pal.border_subtle),
        );
        p.text(
            Pos2::new(rect.right() - 2.0, y - 1.0),
            Align2::RIGHT_BOTTOM,
            format!("{ms:.1}"),
            mono_font(9.0),
            pal.text_disabled,
        );
    }
    let n = d.frame_ms.len();
    if n > 1 {
        let step = width / (n - 1) as f32;
        for (i, w) in d.frame_ms.windows(2).enumerate() {
            let (a, b) = (
                Pos2::new(rect.left() + i as f32 * step, y_of(w[0])),
                Pos2::new(rect.left() + (i + 1) as f32 * step, y_of(w[1])),
            );
            p.line_segment([a, b], Stroke::new(1.5_f32, level_color(w[1], pal)));
        }
    }
    rect.bottom()
}
