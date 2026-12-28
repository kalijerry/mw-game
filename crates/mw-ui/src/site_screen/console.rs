//! 控制台版面：主页只放状态、进度、要选的东西、够不够和装取格，读数收在第二页。

use super::chrome::{draw_action_button, draw_item_badge, draw_panel_shell, tone_colors};
use super::console_layout::{place, Placed, WIDTH};
use super::console_model::{Cell, ConsoleView};
use super::SiteScreen;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::{FONT_CAPTION, FONT_MICRO};
use crate::widgets::{draw_focus_ring, ButtonVariant};

fn placed(s: &SiteScreen, v: &ConsoleView) -> Placed {
    place(v, s.tab, s.rect.x, s.rect.y, s.rect.w, s.size.1)
}

pub(super) fn panel_rect(size: (f32, f32), v: &ConsoleView, tab: usize) -> Rect {
    let width = WIDTH.min((size.0 - 8.0).max(260.0));
    let h = place(v, tab, 0.0, 0.0, width, size.1).height;
    Rect::new(
        ((size.0 - width) / 2.0).floor().max(0.0),
        ((size.1 - h) / 2.0).floor().max(0.0),
        width,
        h,
    )
}

/// 第 `i` 个页面按钮在当前页上的矩形；不在这一页的是空矩形。`i` 等于按钮数时是“关闭”。
pub(super) fn button_rect(s: &SiteScreen, v: &ConsoleView, i: usize) -> Rect {
    let p = placed(s, v);
    if i >= s.buttons.len() {
        return p.close;
    }
    for (row, (_, rects)) in v.choices.iter().zip(&p.choices) {
        for (option, r) in row.options.iter().zip(rects) {
            if option.action == Some(i) {
                return *r;
            }
        }
    }
    for (cell, (slot, take)) in v.cells.iter().zip(&p.cells) {
        if cell.put == Some(i) {
            return *slot;
        }
        if cell.take == Some(i) {
            return *take;
        }
    }
    let extra = v.extras.iter().zip(&p.extras).find(|(&a, _)| a == i);
    extra.map_or(Rect::new(0.0, 0.0, 0.0, 0.0), |(_, r)| *r)
}

/// 点中页签就换页。
pub(super) fn click_tab(s: &mut SiteScreen) -> bool {
    let super::SiteView::Console(v) = &s.view else {
        return false;
    };
    let (x, y) = s.pointer;
    let Some(tab) = placed(s, v).tabs.iter().position(|r| r.contains(x, y)) else {
        return false;
    };
    s.tab = tab;
    s.focus = None;
    s.relayout();
    true
}

fn text(out: &mut DrawList, at: (f32, f32), s: &str, width: f32, dim: bool, align: Align) {
    let t = out.look.tokens();
    let color = if dim {
        t.text_secondary
    } else {
        t.text_primary
    };
    let style = FontStyle::Regular;
    out.styled_text(
        at.0,
        at.1,
        s,
        FONT_CAPTION,
        style,
        Some(width),
        color,
        align,
    );
}

fn button(s: &SiteScreen, out: &mut DrawList, r: Rect, label: &str, i: Option<usize>, on: bool) {
    let hover = r.contains(s.pointer.0, s.pointer.1);
    let variant = if on {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Secondary
    };
    let enabled = on || i.is_some();
    let bp = s.breakpoint();
    draw_action_button(
        out,
        r,
        label,
        variant,
        hover && i.is_some(),
        enabled,
        false,
        bp,
    );
    if i.is_some() && s.focus == i {
        draw_focus_ring(out, r);
    }
}

fn cell(s: &SiteScreen, out: &mut DrawList, c: &Cell, slot: Rect, take: Rect, named: bool) {
    let t = out.look.tokens();
    draw_item_badge(out, slot, c.item, c.color);
    // 设备里没有、背包里也没有的格子压暗。
    if c.count == 0 && c.have == 0 {
        // 密排时格子下没有名字，压得太暗就认不出是什么。
        let alpha = if named { 180 } else { 90 };
        out.fill(slot.inset(1.0), t.surface_recessed.with_alpha(alpha));
    }
    if c.count > 0 {
        let n = c.count.to_string();
        let at = (slot.right() - 2.0, slot.bottom() - 12.0);
        let style = FontStyle::MonoNumeric;
        out.styled_text(
            at.0,
            at.1,
            n,
            FONT_MICRO,
            style,
            None,
            t.text_primary,
            Align::Right,
        );
    }
    let mid = slot.x + slot.w / 2.0;
    // 括号里的档位单独起一行，长名字截掉后几个格子就分不清了。
    // “某某：哪一种”同样分两行。
    let cut = match c.name.find('：') {
        Some(i) => i + '：'.len_utf8(),
        None => c.name.find('（').unwrap_or(c.name.len()),
    };
    let (head, tail) = c.name.split_at(cut);
    for (line, part) in [head, tail].into_iter().enumerate() {
        if named && !part.is_empty() {
            let y = slot.bottom() + 2.0 + 12.0 * line as f32;
            text(out, (mid, y), part, 68.0, true, Align::Center);
        }
    }
    if c.take.is_some() {
        button(s, out, take, &c.take_label, c.take, false);
    }
    if c.put.is_some() && s.focus == c.put {
        draw_focus_ring(out, slot);
    }
}

fn tooltip(s: &SiteScreen, v: &ConsoleView, p: &Placed, out: &mut DrawList) {
    let (x, y) = s.pointer;
    let hit = v
        .cells
        .iter()
        .zip(&p.cells)
        .find(|(_, (r, _))| r.contains(x, y));
    let Some((c, _)) = hit else { return };
    let have = c.have.to_string();
    let hint = if c.put.is_none() {
        c.name.clone()
    } else {
        crate::i18n::tr_args(
            "ui.site.console.put_tip",
            &[("item", &c.name), ("n", &have)],
        )
    };
    crate::widgets::tooltip(out, &hint, x, y, s.size);
}

pub(super) fn draw(s: &SiteScreen, v: &ConsoleView, out: &mut DrawList) {
    let t = out.look.tokens();
    let p = placed(s, v);
    draw_panel_shell(out, s.rect, &s.title, t.accent_primary.fg, None);
    for (i, (r, label)) in p
        .tabs
        .iter()
        .zip(&v.tabs)
        .enumerate()
        .filter(|_| !v.readouts.is_empty())
    {
        button(s, out, *r, label, Some(usize::MAX), i == s.tab);
    }
    let (fg, bg, _) = tone_colors(out, v.tone);
    if p.status.h > 0.0 {
        out.fill(p.status, bg);
        out.fill(Rect::new(p.status.x, p.status.y, 3.0, p.status.h), fg);
        let y = p.status.y + 5.0;
        // 右侧没字时左边用满整行。
        let half = if v.status.1.is_empty() {
            p.status.w - 14.0
        } else {
            p.status.w * 0.6
        };
        text(
            out,
            (p.status.x + 8.0, y),
            &v.status.0,
            half,
            false,
            Align::Left,
        );
        text(
            out,
            (p.status.right() - 6.0, y),
            &v.status.1,
            p.status.w - half,
            false,
            Align::Right,
        );
    }
    if let (Some(r), Some(f)) = (p.progress, v.progress) {
        bar(out, r, f, fg);
    }
    for (row, (at, rects)) in v.choices.iter().zip(&p.choices) {
        text(out, *at, &row.caption, s.rect.w - 20.0, true, Align::Left);
        for (option, r) in row.options.iter().zip(rects) {
            button(s, out, *r, &option.label, option.action, option.selected);
            if let Some((id, color)) = option.item {
                let side = r.h - 4.0;
                let at = Rect::new(r.x + 2.0, r.y + 2.0, side, side);
                draw_item_badge(out, at, Some(id), color);
            }
        }
    }
    for (m, r) in v.meters.iter().zip(&p.meters) {
        let mut left = r.x;
        if let Some((id, color)) = m.item {
            draw_item_badge(out, Rect::new(left, r.y + 1.0, 16.0, 16.0), Some(id), color);
            left += 18.0;
        }
        let width = r.x + 76.0 - left;
        text(out, (left, r.y + 3.0), &m.label, width, true, Align::Left);
        let track = Rect::new(r.x + 80.0, r.y + 4.0, r.w - 174.0, 9.0);
        bar(out, track, m.ratio, tone_colors(out, m.tone).0);
        text(
            out,
            (r.right(), r.y + 3.0),
            &m.value,
            88.0,
            false,
            Align::Right,
        );
    }
    for (c, (slot, take)) in v.cells.iter().zip(&p.cells) {
        cell(s, out, c, *slot, *take, !p.compact);
    }
    for (&i, r) in v.extras.iter().zip(&p.extras) {
        if let Some(label) = s.buttons.get(i) {
            button(s, out, *r, label, Some(i), false);
        }
    }
    let lines = v.notes.iter().zip(&p.notes);
    for ((k, val), r) in lines {
        if val.is_empty() {
            text(out, (r.x, r.y + 2.0), k, r.w, false, Align::Left);
            continue;
        }
        // 半宽的行里标签常比内容长。
        let split = if r.w < WIDTH / 2.0 { 0.6 } else { 0.3 };
        text(out, (r.x, r.y + 2.0), k, r.w * split, true, Align::Left);
        let at = (r.right(), r.y + 2.0);
        text(out, at, val, r.w * (1.0 - split), false, Align::Right);
    }
    for ((k, val), r) in v.readouts.iter().zip(&p.readouts) {
        text(out, (r.x, r.y + 2.0), k, r.w * 0.6, true, Align::Left);
        text(
            out,
            (r.right(), r.y + 2.0),
            val,
            r.w * 0.4,
            false,
            Align::Right,
        );
    }
    let close = crate::i18n::tr("ui.label.close");
    button(s, out, p.close, &close, Some(s.buttons.len()), false);
    tooltip(s, v, &p, out);
}

fn bar(out: &mut DrawList, r: Rect, f: f32, color: crate::draw::Color) {
    let t = out.look.tokens();
    out.fill(r, t.surface_recessed);
    let inner = r.inset(1.0);
    let w = (inner.w * f.clamp(0.0, 1.0)).max(0.0);
    out.fill(Rect::new(inner.x, inner.y, w, inner.h), color);
    out.frame(r, t.border_subtle, 1.0);
}
