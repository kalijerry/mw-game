//! 能源与核电控制台的几何布局计算（从 `power.rs` 拆出以保持职责单一）。

use super::model::PowerView;
use super::{SiteScreen, BTN_H, GAP};
use crate::draw::Rect;
use crate::theme::PAD;
use crate::tokens::Breakpoint;

pub(super) fn has_danger_zone(v: &PowerView) -> bool {
    v.scram_all_idx.is_some() || !v.scram_indices.is_empty()
}

pub(super) fn danger_indices(v: &PowerView) -> Vec<usize> {
    let mut out = Vec::new();
    if let Some(i) = v.scram_all_idx {
        out.push(i);
    }
    for &i in &v.scram_indices {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

pub(super) fn other_indices(buttons: usize, v: &PowerView) -> Vec<usize> {
    let danger = danger_indices(v);
    let unit_btns: Vec<usize> = v.units.iter().filter_map(|u| u.action_idx).collect();
    (0..buttons)
        .filter(|i| !danger.contains(i) && !unit_btns.contains(i))
        .collect()
}

pub(super) fn panel_rect(size: (f32, f32), v: &PowerView, buttons: usize) -> Rect {
    let compact = Breakpoint::from_size(size.0, size.1) == Breakpoint::Compact;
    let w = (size.0 - 16.0).clamp(300.0, if compact { 600.0 } else { 540.0 });
    let unit_cols = if compact || v.units.len() <= 1 { 1 } else { 2 };
    let unit_rows = v.units.len().div_ceil(unit_cols);
    let card_h = if compact { 44.0 } else { 52.0 };
    let summary_h = if compact { 66.0 } else { 78.0 };
    let other_rows = other_indices(buttons, v).len().div_ceil(2);
    let danger = danger_indices(v);
    let danger_h = if danger.is_empty() {
        0.0
    } else {
        22.0 + danger.len().div_ceil(2) as f32 * (BTN_H + GAP)
    };
    let notes_h = v.notes.len().min(3) as f32 * 18.0;
    let want_h = 34.0
        + summary_h
        + GAP
        + unit_rows as f32 * (card_h + GAP)
        + notes_h
        + other_rows as f32 * (BTN_H + GAP)
        + danger_h
        + BTN_H
        + PAD * 2.0
        + 8.0;
    let h = want_h.min((size.1 - 12.0).max(240.0));
    Rect::new(
        ((size.0 - w) * 0.5).floor().max(0.0),
        ((size.1 - h) * 0.5).floor().max(0.0),
        w,
        h,
    )
}

pub(super) fn unit_card_rect(s: &SiteScreen, v: &PowerView, idx: usize) -> Rect {
    let compact = s.breakpoint() == Breakpoint::Compact;
    let cols = if compact || v.units.len() <= 1 { 1 } else { 2 };
    let inner_w = s.rect.w - 2.0 * PAD;
    let card_w = (inner_w - GAP * (cols - 1) as f32) / cols as f32;
    let card_h = if compact { 44.0 } else { 52.0 };
    let summary_h = if compact { 66.0 } else { 78.0 };
    let top = s.rect.y + 34.0 + summary_h + GAP;
    Rect::new(
        s.rect.x + PAD + (idx % cols) as f32 * (card_w + GAP),
        top + (idx / cols) as f32 * (card_h + GAP),
        card_w,
        card_h,
    )
}

pub(super) fn danger_rect(s: &SiteScreen, v: &PowerView) -> Rect {
    let danger = danger_indices(v);
    let inner_w = s.rect.w - 2.0 * PAD;
    let rows = danger.len().div_ceil(2);
    let h = 22.0 + rows as f32 * (BTN_H + GAP) + 2.0;
    let y = s.rect.bottom() - PAD - BTN_H - GAP - h;
    Rect::new(s.rect.x + PAD, y, inner_w, h)
}

pub(super) fn button_rect(s: &SiteScreen, v: &PowerView, i: usize) -> Rect {
    let inner_w = s.rect.w - 2.0 * PAD;
    let x0 = s.rect.x + PAD;
    if i >= s.buttons.len() {
        return Rect::new(x0, s.rect.bottom() - PAD - BTN_H, inner_w, BTN_H);
    }
    if let Some((ui, _)) = v
        .units
        .iter()
        .enumerate()
        .find(|(_, u)| u.action_idx == Some(i))
    {
        let card = unit_card_rect(s, v, ui);
        let bw = 88.0_f32.min((card.w * 0.44).max(52.0));
        return Rect::new(card.right() - bw - 6.0, card.bottom() - 24.0, bw, 20.0);
    }
    let danger = danger_indices(v);
    if let Some(pos) = danger.iter().position(|&idx| idx == i) {
        let zone = danger_rect(s, v);
        let cols = danger.len().clamp(1, 2);
        let w = (zone.w - 12.0 - GAP * (cols - 1) as f32) / cols as f32;
        return Rect::new(
            zone.x + 6.0 + (pos % cols) as f32 * (w + GAP),
            zone.y + 18.0 + (pos / cols) as f32 * (BTN_H + GAP),
            w,
            BTN_H,
        );
    }
    let others = other_indices(s.buttons.len(), v);
    let pos = others.iter().position(|&idx| idx == i).unwrap_or(0);
    let cols = if others.len() > 1 { 2 } else { 1 };
    let w = (inner_w - GAP * (cols - 1) as f32) / cols as f32;
    let rows = others.len().div_ceil(cols);
    let dh = if has_danger_zone(v) {
        danger_rect(s, v).h + GAP
    } else {
        0.0
    };
    let top = s.rect.bottom() - PAD - BTN_H - GAP - dh - rows as f32 * (BTN_H + GAP);
    Rect::new(
        x0 + (pos % cols) as f32 * (w + GAP),
        top + (pos / cols) as f32 * (BTN_H + GAP),
        w,
        BTN_H,
    )
}
