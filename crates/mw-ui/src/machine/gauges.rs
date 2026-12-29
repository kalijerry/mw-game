//! 机器工控量表与只读读数卡片绘制：工艺流向条、竖直流体液柱槽、分段储能条与等宽读数表。

use super::{GaugeKind, MachineModel, MachineScreen, Tone, ROW_HEIGHT};
use crate::console_frame::{draw_console_card, draw_icon_badge, draw_segmented_bar};
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::metal::grouped;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::fluid_bar::{draw_fluid_bar, FluidBarOrientation, FluidBarSpec};
use crate::widgets::gauge::{draw_flow_bar, FlowState};

/// 将 `"标签：数值"` 或 `"标签: 数值"` 拆分为左右列，便于计量表与断电记录仪等宽右对齐排版。
fn split_kv(row: &str) -> Option<(&str, &str)> {
    row.split_once('：')
        .or_else(|| row.split_once(": "))
        .filter(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty())
}

impl MachineScreen {
    /// 将只读文字行渲染为带分隔发丝线与右对齐等宽读数的工控卡片（单机与联机共用）。
    pub(super) fn draw_readout_rows(&self, machine: &dyn MachineModel, out: &mut DrawList) {
        let rows = machine.rows();
        if rows.is_empty() {
            return;
        }
        let tokens = out.look.tokens();
        let w = crate::widgets::grid_width(9);
        let h = rows.len() as f32 * ROW_HEIGHT + 6.0;
        let top = if machine.spec().slots.is_empty() && machine.spec().gauges.is_empty() {
            self.origin.1 - 2.0
        } else {
            self.origin.1 + (machine.spec().height - h - 4.0).max(0.0)
        };
        let card = Rect::new(self.origin.0, top, w, h);
        draw_console_card(out, card, None);
        for (i, row) in rows.iter().enumerate() {
            let y = top + 2.0 + i as f32 * ROW_HEIGHT;
            if i > 0 {
                out.fill(
                    Rect::new(card.x + 6.0, y - 1.0, (card.w - 12.0).max(0.0), 1.0),
                    tokens.border_subtle.with_alpha(140),
                );
            }
            if let Some((k, v)) = split_kv(row) {
                out.styled_text(
                    card.x + 8.0,
                    y + 2.0,
                    k.trim(),
                    FONT_CAPTION,
                    FontStyle::Regular,
                    Some((card.w * 0.56).max(40.0)),
                    tokens.text_secondary,
                    Align::Left,
                );
                out.styled_text(
                    card.right() - 8.0,
                    y + 2.0,
                    v.trim(),
                    FONT_CAPTION,
                    FontStyle::MonoNumeric,
                    Some((card.w * 0.44).max(40.0)),
                    tokens.text_primary,
                    Align::Right,
                );
            } else {
                out.styled_text(
                    card.x + 8.0,
                    y + 2.0,
                    row.as_str(),
                    FONT_CAPTION,
                    FontStyle::MonoNumeric,
                    Some((card.w - 16.0).max(40.0)),
                    if i == 0 {
                        tokens.text_primary
                    } else {
                        tokens.text_secondary
                    },
                    Align::Left,
                );
            }
        }
    }

    /// 绘制所有工控量表并返回悬停提示（零发声）。
    pub(super) fn draw_gauges(
        &self,
        machine: &dyn MachineModel,
        out: &mut DrawList,
    ) -> Option<String> {
        let tokens = out.look.tokens();
        let (px, py) = self.panel.pointer;
        let tone = machine.tone();
        let mut hint = None;
        for (i, g) in machine.spec().gauges.iter().enumerate() {
            let r = Rect::new(
                self.origin.0 + g.rect.x,
                self.origin.1 + g.rect.y,
                g.rect.w,
                g.rect.h,
            );
            let (v, max) = machine.gauge(i);
            let f = if max == 0 {
                0.0
            } else {
                (v as f32 / max as f32).clamp(0.0, 1.0)
            };
            match g.kind {
                GaugeKind::Progress => self.draw_progress_gauge(machine, out, r, f, tone),
                GaugeKind::Energy => draw_energy_bar(out, r, f),
                GaugeKind::Fluid(c) => {
                    let spec = FluidBarSpec {
                        orientation: FluidBarOrientation::Vertical,
                        amount: v as f32,
                        capacity: max as f32,
                        fluid_color: (c != Color(0, 0, 0, 255)).then_some(c),
                        unit: "mL",
                        empty_hint: "",
                        show_label: false,
                    };
                    draw_fluid_bar(out, r, &spec);
                    // 够宽的液槽在下面写名字和现量。
                    if r.w >= 24.0 {
                        draw_tank_caption(out, r, &g.label, v);
                    }
                }
            }
            if r.contains(px, py) {
                hint = Some(match g.kind {
                    GaugeKind::Fluid(_) => {
                        format!("{} {} / {} mL", g.label, grouped(v), grouped(max))
                    }
                    GaugeKind::Energy => match machine.fuel_burn_hint() {
                        Some(extra) => format!("{} {v}/{max} · {extra}", g.label),
                        None => format!("{} {v}/{max}", g.label),
                    },
                    GaugeKind::Progress => format!("{} {v}/{max}", g.label),
                });
            }
            if matches!(g.kind, GaugeKind::Progress) {
                self.draw_progress_footer(machine, out, r, f);
            }
        }
        let _ = tokens;
        hint
    }

    fn draw_progress_gauge(
        &self,
        machine: &dyn MachineModel,
        out: &mut DrawList,
        r: Rect,
        f: f32,
        tone: Tone,
    ) {
        let tokens = out.look.tokens();
        if machine.is_storage() {
            let color = match machine.power_flow() {
                Some(net) if net > 0 => tokens.func_logistics.fg,
                Some(net) if net < 0 => tokens.func_power.fg,
                _ => tokens.func_power.fg,
            };
            draw_segmented_bar(out, r, f, 20, color);
            return;
        }
        let state = match tone {
            Tone::Running => FlowState::Running,
            Tone::Blocked => FlowState::Blocked,
            Tone::Waiting | Tone::Quiet => FlowState::Paused,
        };
        draw_flow_bar(out, r, f, state, self.phase, self.reduced_motion);
    }

    fn draw_progress_footer(
        &self,
        machine: &dyn MachineModel,
        out: &mut DrawList,
        r: Rect,
        f: f32,
    ) {
        let tokens = out.look.tokens();
        let pct = format!("{}%", (f * 100.0) as u32);
        out.styled_text(
            r.x + r.w * 0.5,
            r.bottom() + 4.0,
            pct,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            None,
            tokens.text_secondary,
            Align::Center,
        );
        // 储能净充放方向箭标（充入翠绿 / 放出琥珀）。
        if let Some(net) = machine.power_flow().filter(|&n| n != 0) {
            let (sem, icon, tag) = if net > 0 {
                (tokens.func_logistics, IconKind::ArrowUp, format!("+{net}"))
            } else {
                (tokens.func_power, IconKind::ArrowDown, format!("{net}"))
            };
            let badge = Rect::new(r.right() - 78.0, r.bottom() + 2.0, 78.0, 15.0);
            draw_icon_badge(out, badge, Some(icon), &tag, sem, true);
        }
        // 多批次并行微指示点（batches.len() > 1）。
        let batches = machine.active_batches();
        if batches > 1 {
            let shown = batches.min(6);
            let dot_w = 5.0;
            let gap = 2.0;
            let total_w = shown as f32 * dot_w + (shown.saturating_sub(1)) as f32 * gap;
            let sx = r.x + (r.w - total_w) * 0.5;
            let sy = (r.y - 8.0).max(self.origin.1);
            for idx in 0..shown {
                let c = if idx == 0 {
                    tokens.func_process.fg
                } else {
                    tokens.func_logistics.fg
                };
                out.fill(
                    Rect::new(sx + idx as f32 * (dot_w + gap), sy, dot_w, 4.0),
                    c,
                );
            }
            out.styled_text(
                sx + total_w + 4.0,
                sy - 3.0,
                format!("×{batches}"),
                FONT_MICRO,
                FontStyle::MonoNumeric,
                None,
                tokens.func_process.fg,
                Align::Left,
            );
        }
    }
}

/// 液槽下的两行字：液体名与现量（毫升）。
fn draw_tank_caption(out: &mut DrawList, r: Rect, name: &str, amount: u64) {
    let tokens = out.look.tokens();
    let x = r.x + r.w * 0.5;
    let lines = [
        (name.to_owned(), FontStyle::Regular, tokens.text_secondary),
        (grouped(amount), FontStyle::MonoNumeric, tokens.text_primary),
    ];
    for (i, (text, style, color)) in lines.into_iter().enumerate() {
        let y = r.bottom() + 2.0 + i as f32 * 12.0;
        out.styled_text(
            x,
            y,
            text,
            FONT_MICRO,
            style,
            Some(46.0),
            color,
            Align::Center,
        );
    }
}

/// 绘制燃料/供电竖直工控条（四分位刻度、顶部液面高光与 `func_power` 语义填充）。
fn draw_energy_bar(out: &mut DrawList, rect: Rect, frac: f32) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.skin("bar_energy_frame", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(rect, rad, tokens.border_default, 1.0);
    });
    let inner = rect.inset(1.0);
    if inner.w > 0.0 && inner.h > 0.0 {
        out.with_clip(inner, |out| {
            let f = frac.clamp(0.0, 1.0);
            if f > 0.0 {
                let fh = (inner.h * f).max(1.0);
                let fill_r = Rect::new(inner.x, inner.bottom() - fh, inner.w, fh);
                out.skin("bar_energy", fill_r, |out| {
                    out.fill(fill_r, tokens.func_power.fg);
                    out.fill(
                        Rect::new(fill_r.x, fill_r.y, fill_r.w, 1.0),
                        tokens.text_primary.with_alpha(200),
                    );
                });
            }
            let tick_c = tokens.border_highlight.with_alpha(130);
            for step in [0.25_f32, 0.5, 0.75] {
                let ty = inner.bottom() - inner.h * step;
                let tw = (inner.w * 0.4).clamp(3.0, 6.0);
                out.fill(Rect::new(inner.x, ty, tw, 1.0), tick_c);
            }
        });
    }
}
