//! 机器窗口顶部的工控状态条：语义色左指示条、图标徽章与截断悬停提示。

use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Radius, SemanticColor, FONT_CAPTION};
use crate::widgets::{text_width, tooltip};

/// 状态条高度，连同它下面的间距。
pub(crate) const BAR_SPACE: f32 = 26.0;

/// 状态的性质，决定色块颜色与图标徽章。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// 在生产。
    Running,
    /// 等玩家放料或选配方。
    Waiting,
    /// 出了问题：没电、堵了、档位不够。
    Blocked,
    /// 停机或没有可说的。
    #[default]
    Quiet,
}

/// 复用共享字符宽度估算函数按可用宽度截断文字。
fn clipped(text: &str, width: f32) -> (String, bool) {
    let mut used = 0.0;
    for (at, c) in text.char_indices() {
        let mut buf = [0u8; 4];
        used += text_width(c.encode_utf8(&mut buf));
        if used > width - TEXT_SIZE {
            return (format!("{}…", &text[..at]), true);
        }
    }
    (text.to_owned(), false)
}

/// 色块颜色；安静的状态不画色块（状态条上用次要文字色）。
pub(crate) fn color(tone: Tone) -> Option<Color> {
    match tone {
        Tone::Running => Some(GOOD),
        Tone::Waiting => Some(ENERGY),
        Tone::Blocked => Some(WARN),
        Tone::Quiet => None,
    }
}

fn tone_style(out: &DrawList, tone: Tone) -> (SemanticColor, IconKind) {
    let t = out.look.tokens();
    match tone {
        Tone::Running => (t.func_logistics, IconKind::Process),
        Tone::Waiting => (t.func_power, IconKind::Info),
        Tone::Blocked => (t.func_danger, IconKind::Warn),
        Tone::Quiet => (SemanticColor::from_fg(t.text_secondary), IconKind::Gear),
    }
}

/// 绘制「暮锻曜仪」工控状态条（阻塞态支持 `alert_alpha` 呼吸因子；`reduced_motion` 恒为 1.0）。
pub(crate) fn draw(
    out: &mut DrawList,
    bar: Rect,
    tone: Tone,
    text: &str,
    alert_alpha: f32,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let tokens = out.look.tokens();
    let (sem, icon) = tone_style(out, tone);
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let pulse = if tone == Tone::Blocked {
        alert_alpha.clamp(0.45, 1.0)
    } else {
        1.0
    };
    let bg = if tone == Tone::Quiet {
        tokens.surface_recessed
    } else {
        sem.bg
            .with_alpha((f32::from(sem.bg.3) * pulse).round() as u8)
    };
    out.fill_rounded(bar, rad, bg);
    out.frame_rounded(
        bar,
        rad,
        if tone == Tone::Quiet {
            tokens.border_subtle
        } else {
            sem.border
                .with_alpha((f32::from(sem.border.3) * pulse).round() as u8)
        },
        1.0,
    );
    let mark = sem.fg.with_alpha((255.0 * pulse).round() as u8);
    out.fill(
        Rect::new(bar.x + 1.0, bar.y + 1.0, 4.0, (bar.h - 2.0).max(0.0)),
        mark,
    );
    let icon_s = 12.0;
    out.icon(
        Rect::new(bar.x + 9.0, bar.y + (bar.h - icon_s) * 0.5, icon_s, icon_s),
        icon,
        mark,
    );
    let tx = bar.x + 25.0;
    let avail = (bar.right() - tx - 6.0).max(16.0);
    let (short, cut) = clipped(text, avail);
    out.styled_text(
        tx,
        bar.y + (bar.h - FONT_CAPTION) * 0.5,
        short,
        FONT_CAPTION,
        if tone == Tone::Blocked {
            FontStyle::Semibold
        } else {
            FontStyle::Regular
        },
        Some(avail),
        if tone == Tone::Quiet {
            tokens.text_secondary
        } else {
            tokens.text_primary
        },
        Align::Left,
    );
    if cut && bar.contains(pointer.0, pointer.1) {
        tooltip(out, text, pointer.0, pointer.1, screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_reasons_are_cut_and_short_ones_kept() {
        assert_eq!(clipped("运转中", 300.0), ("运转中".to_owned(), false));
        let (short, cut) = clipped(&"缺料".repeat(40), 200.0);
        assert!(cut && short.ends_with('…') && short.chars().count() < 20);
    }
}
