//! 从 `widgets` 拆出：`text_width`、`text_width_at`、`tooltip_lines` 等。

use super::*;

/// 估算 [`TEXT_SIZE`] 字号下的文本逻辑宽度（ASCII 7px，非 ASCII 13px）。
pub fn text_width(text: &str) -> f32 {
    text.chars()
        .map(|c| if c.is_ascii() { 7.0 } else { 13.0 })
        .sum()
}

/// 按指定字号缩放估算文本逻辑宽度。
pub fn text_width_at(text: &str, size: f32) -> f32 {
    text_width(text) * (size / TEXT_SIZE)
}

/// 按估算宽度换行；英文尽量在空格处断开，收尾标点不放在行首。
pub(crate) fn wrap(text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for c in part.chars() {
            line.push(c);
            if text_width(&line) <= width || line.chars().count() == 1 {
                continue;
            }
            match line.rfind(' ').filter(|&i| i > 0 && c.is_ascii()) {
                Some(i) => {
                    let rest = line.split_off(i + 1);
                    lines.push(line.trim_end().to_owned());
                    line = rest;
                }
                None => {
                    line.pop();
                    let carried = if "、，。；：！？）」”…".contains(c) && line.chars().count() > 1
                    {
                        line.pop()
                    } else {
                        None
                    };
                    lines.push(std::mem::take(&mut line));
                    line.extend(carried);
                    line.push(c);
                }
            }
        }
        lines.push(line);
    }
    lines
}

/// 同 [`wrap`]，按指定字号估算宽度。
pub(crate) fn wrap_at(text: &str, width: f32, size: f32) -> Vec<String> {
    wrap(text, width * (TEXT_SIZE / size))
}

/// 多行的鼠标提示，第一行是标题，其余行颜色淡一些；配色随外观变化。
pub fn tooltip_lines(out: &mut DrawList, lines: &[&str], x: f32, y: f32, screen: (f32, f32)) {
    let w = lines.iter().map(|l| text_width(l)).fold(0.0, f32::max) + 12.0;
    let h = 8.0 + 16.0 * lines.len() as f32;
    let tx = if x + 14.0 + w > screen.0 {
        (x - 14.0 - w).max(0.0)
    } else {
        x + 14.0
    };
    let ty = if y + 14.0 + h > screen.1 {
        (y - 14.0 - h).max(0.0)
    } else {
        y + 14.0
    };
    let r = Rect::new(tx, ty, w, h);
    let (bg, border, border_w, title_c, body_c) = if let Some(p) = out.look.palette() {
        let bw = if out.look.flat() { 1.0 } else { 2.0 };
        (p.panel.with_alpha(TIP_BG.3), p.accent, bw, p.ink, p.dim)
    } else {
        (TIP_BG, ACCENT_DIM, 1.5, TEXT, TEXT_DIM)
    };
    let look = out.lift_look();
    out.skin("tooltip", r, |out| {
        out.fill(r, bg);
        out.frame(r, border, border_w);
    });
    for (i, line) in lines.iter().enumerate() {
        let color = if i == 0 { title_c } else { body_c };
        out.plain_text(
            tx + 6.0,
            ty + 4.0 + 16.0 * i as f32,
            *line,
            TEXT_SIZE,
            color,
            Align::Left,
        );
    }
    out.look = look;
    crate::draw::hint_tooltip(out, r, lines);
}

/// 把 `cols × rows` 个格子排成网格，返回行优先的格子矩形。
pub fn grid_rects(x: f32, y: f32, cols: usize, rows: usize) -> Vec<Rect> {
    let step = SLOT_SIZE + SLOT_GAP;
    (0..cols * rows)
        .map(|i| {
            Rect::new(
                x + (i % cols) as f32 * step,
                y + (i / cols) as f32 * step,
                SLOT_SIZE,
                SLOT_SIZE,
            )
        })
        .collect()
}

pub fn grid_width(cols: usize) -> f32 {
    cols as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP
}

/// 在目标矩形内绘制手柄/键盘网格焦点高亮框（不越出矩形边界）。
pub fn draw_focus_ring(out: &mut DrawList, rect: Rect) {
    out.frame(rect, ACCENT, 2.0);
    out.frame(rect.inset(2.0), TEXT, 1.0);
}

/// 同步网格尺寸并按方向步进焦点，返回新下标。供背包、创造栏、库网终端与设置页共用。
pub fn nav_grid(
    focus: &mut crate::keybinds::gamepad::GridFocus,
    cols: usize,
    len: usize,
    wrap: bool,
    dir: crate::keybinds::gamepad::NavDir,
) -> usize {
    focus.cols = cols;
    focus.len = len;
    focus.wrap = wrap;
    focus.move_dir(dir)
}
