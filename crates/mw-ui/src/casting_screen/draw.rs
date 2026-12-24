//! 砂床窗口的绘制：保留砂床格子与流动铜水动画，外框/页签/按钮统一至「暮锻曜仪」工控样式。

use super::*;
use crate::console_frame::{draw_console_button, draw_console_panel_skinned, draw_console_scrim};
use crate::draw::{Align, FontStyle, IconKind};
use crate::tokens::{FONT_BODY, FONT_CAPTION};
use crate::widgets::controls::{tab_styled, TabLayout};
use crate::widgets::{draw_focus_ring, ButtonVariant};

const SAND: [Color; 2] = [Color::rgb(0xa67c4e), Color::rgb(0x9c7346)];
const MOLD: Color = Color::rgb(0x5d3f26);
const CHANNEL: Color = Color::rgb(0x3d2817);
/// 铜水从最烫到冷透。
const METAL: [Color; 4] = [
    Color::rgb(0xfff2c0),
    Color::rgb(0xffb034),
    Color::rgb(0xdd5a1c),
    Color::rgb(0xcf9150),
];

fn mix(a: Color, b: Color, t: f32) -> Color {
    let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    Color(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 255)
}

/// 到达后又过了 `age` 格时间的铜水颜色。
fn metal(age: f32) -> Color {
    let t = (age / COOL_TAIL).clamp(0.0, 1.0) * (METAL.len() - 1) as f32;
    let i = (t as usize).min(METAL.len() - 2);
    mix(METAL[i], METAL[i + 1], t - i as f32)
}

impl CastingScreen {
    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel_skinned(
            out,
            self.rect,
            &tr("ui.casting.title"),
            Some(tokens.accent_primary.fg),
            "panel_forge",
        );
        self.draw_bed(out);
        let v = &self.view;
        let (x, y) = (self.rect.x + PAD, self.bed().bottom() + 12.0);
        out.styled_text(
            x,
            y,
            v.tin.as_str(),
            FONT_BODY,
            FontStyle::MonoNumeric,
            Some((self.rect.w - 2.0 * PAD - 68.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        for (i, line) in v.lines.iter().enumerate() {
            let last = i + 1 == v.lines.len();
            let color = if last && v.warn {
                tokens.func_danger.fg
            } else {
                tokens.text_secondary
            };
            let at = y + 22.0 + 17.0 * i as f32;
            out.styled_text(
                x,
                at,
                line.as_str(),
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                Some((self.rect.w - 2.0 * PAD).max(60.0)),
                color,
                Align::Left,
            );
        }
        let tab_count = v.tabs.len();
        for (i, (r, on, label, cmd)) in self.controls().into_iter().enumerate() {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            if i < tab_count {
                tab_styled(
                    out,
                    r,
                    &label,
                    TabLayout::Horizontal,
                    i == v.tab,
                    hover,
                    false,
                );
                if i == v.tab {
                    draw_focus_ring(out, r);
                }
            } else {
                let (variant, icon) = match cmd {
                    Some(CastingCmd::Pour) => (ButtonVariant::Primary, Some(IconKind::Process)),
                    Some(CastingCmd::Recall) => (ButtonVariant::Secondary, Some(IconKind::Star)),
                    Some(CastingCmd::Smooth) => (ButtonVariant::Secondary, Some(IconKind::Refresh)),
                    Some(CastingCmd::Tin(_)) => (ButtonVariant::Secondary, None),
                    None => (ButtonVariant::Ghost, Some(IconKind::Close)),
                    Some(CastingCmd::Dig(_, _) | CastingCmd::Tab(_)) => {
                        (ButtonVariant::Secondary, None)
                    }
                };
                draw_console_button(out, r, &label, variant, icon, hover, on);
            }
        }
    }

    fn draw_bed(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let (bed, c) = (self.bed(), self.cell);
        let cols = usize::from(self.view.width).max(1);
        let square = |i: usize| {
            let (x, y) = ((i % cols) as f32, (i / cols) as f32);
            Rect::new(bed.x + x * c, bed.y + y * c, c, c)
        };
        for (i, kind) in self.view.cells.iter().enumerate() {
            let r = square(i);
            let sand = SAND[(i % cols * 7 + i / cols * 5) % 3 % 2];
            out.fill(r, [sand, CHANNEL, MOLD][*kind as usize]);
            let above = i.checked_sub(cols).map(|a| self.view.cells[a]);
            // 上沿一道暗边，看得出是凹下去的。
            if *kind != CastCell::Sand && above == Some(CastCell::Sand) {
                out.fill(Rect::new(r.x, r.y, c, 2.0), Color(0, 0, 0, 90));
            }
        }
        let front = self.seconds * FLOW_SPEED;
        for (i, steps) in &self.view.flow {
            let age = front - *steps as f32;
            if age >= 0.0 {
                out.fill(square(usize::from(*i)), metal(age));
            }
        }
        if let Some((x, y)) = self.cell_at(self.pointer) {
            let i = usize::from(y) * cols + usize::from(x);
            out.frame(square(i), tokens.border_highlight, 1.0);
        }
        out.frame(bed, tokens.border_default, 2.0);
    }
}
