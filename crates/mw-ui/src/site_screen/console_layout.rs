//! 控制台版面的几何：绘制和点击用同一份矩形。

use super::console_model::ConsoleView;
use crate::draw::Rect;
use crate::theme::PAD;

pub(super) const WIDTH: f32 = 376.0;
const GAP: f32 = 4.0;
const CAPTION_H: f32 = 16.0;
const OPTION_H: f32 = 26.0;
pub(super) const METER_H: f32 = 18.0;
pub(super) const ROW_H: f32 = 18.0;
pub(super) const CELL: f32 = 36.0;
const CELL_PITCH: f32 = 70.0;
const CELL_BLOCK: f32 = 84.0;
const PER_LINE: usize = 5;
const SMALL_PITCH: f32 = 40.0;
const SMALL_PER_LINE: usize = 9;

/// 一页上各块的位置；不在当前页的东西不占地方。
#[derive(Default)]
pub(super) struct Placed {
    pub tabs: [Rect; 2],
    pub status: Rect,
    pub progress: Option<Rect>,
    pub notes: Vec<Rect>,
    /// 每组的标题位置与各项矩形。
    pub choices: Vec<((f32, f32), Vec<Rect>)>,
    pub meters: Vec<Rect>,
    /// 每格的物品框与取回按钮。
    pub cells: Vec<(Rect, Rect)>,
    /// 格子太多时密排，名字改在悬停时看。
    pub compact: bool,
    pub readouts: Vec<Rect>,
    pub extras: Vec<Rect>,
    pub close: Rect,
    pub height: f32,
}

/// 以 `(x, y)` 为窗口左上角摆版。
pub(super) fn place(v: &ConsoleView, tab: usize, x: f32, y: f32, width: f32) -> Placed {
    let mut p = Placed::default();
    let left = x + PAD;
    let full = width - 2.0 * PAD;
    // 没有读数就不摆页签，没有状态就不留状态行。
    let pages = !v.readouts.is_empty();
    for (i, r) in p.tabs.iter_mut().enumerate().filter(|_| pages) {
        *r = Rect::new(x + width - PAD - (2 - i) as f32 * 52.0, y + 4.0, 50.0, 20.0);
    }
    let mut at = y + 30.0;
    if !v.status.0.is_empty() || !v.status.1.is_empty() {
        p.status = Rect::new(left, at, full, 22.0);
        at += 28.0;
    }
    if tab == 0 {
        for _ in &v.notes {
            p.notes.push(Rect::new(left, at, full, ROW_H));
            at += ROW_H;
        }
        if v.progress.is_some() {
            p.progress = Some(Rect::new(left, at, full, 10.0));
            at += 16.0;
        }
        for row in &v.choices {
            let n = row.options.len().max(1);
            let w = (full - GAP * (n - 1) as f32) / n as f32;
            let top = at + CAPTION_H;
            let options = (0..row.options.len())
                .map(|i| Rect::new(left + i as f32 * (w + GAP), top, w, OPTION_H))
                .collect();
            p.choices.push(((left, at), options));
            at = top + OPTION_H + 6.0;
        }
        for _ in &v.meters {
            p.meters.push(Rect::new(left, at, full, METER_H));
            at += METER_H;
        }
        p.compact = v.cells.len() > 2 * PER_LINE && v.cells.iter().all(|c| c.take.is_none());
        if p.compact {
            at += 8.0;
            let start = left + (full - SMALL_PER_LINE as f32 * SMALL_PITCH) / 2.0;
            for i in 0..v.cells.len() {
                let cx = start + (i % SMALL_PER_LINE) as f32 * SMALL_PITCH;
                let cy = at + (i / SMALL_PER_LINE) as f32 * SMALL_PITCH;
                let slot = Rect::new(cx + (SMALL_PITCH - CELL) / 2.0, cy, CELL, CELL);
                p.cells.push((slot, Rect::new(0.0, 0.0, 0.0, 0.0)));
            }
            at += v.cells.len().div_ceil(SMALL_PER_LINE) as f32 * SMALL_PITCH;
        } else if !v.cells.is_empty() {
            at += 8.0;
            let per = v.cells.len().min(PER_LINE);
            let start = left + (full - per as f32 * CELL_PITCH) / 2.0;
            for i in 0..v.cells.len() {
                let cx = start + (i % PER_LINE) as f32 * CELL_PITCH;
                let cy = at + (i / PER_LINE) as f32 * CELL_BLOCK;
                let slot = Rect::new(cx + (CELL_PITCH - CELL) / 2.0, cy, CELL, CELL);
                let take = Rect::new(cx + 11.0, cy + CELL + 27.0, CELL_PITCH - 22.0, 18.0);
                p.cells.push((slot, take));
            }
            at += v.cells.len().div_ceil(PER_LINE) as f32 * CELL_BLOCK;
        }
        // 按钮多时排三列。
        let columns = match v.extras.len() {
            0..=4 => 1,
            5..=6 => 2,
            _ => 3,
        };
        let w = (full - GAP * (columns - 1) as f32) / columns as f32;
        for i in 0..v.extras.len() {
            if i % columns == 0 {
                at += GAP;
            }
            let x = left + (i % columns) as f32 * (w + GAP);
            p.extras.push(Rect::new(x, at, w, OPTION_H));
            if i % columns == columns - 1 || i + 1 == v.extras.len() {
                at += OPTION_H;
            }
        }
    } else {
        for _ in &v.readouts {
            p.readouts.push(Rect::new(left, at, full, ROW_H));
            at += ROW_H;
        }
    }
    at += 8.0;
    p.close = Rect::new(left, at, full, OPTION_H);
    p.height = at + OPTION_H + PAD - y;
    p
}
