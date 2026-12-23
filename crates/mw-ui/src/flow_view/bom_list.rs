//! 扁平 BOM 原料总表视图绘制与滚动/筛选交互（复用 `Look` 与 `widgets.rs`）。

use mw_items::bom::{BomSummary, Craftability};
use mw_items::ItemRegistry;

use super::bom_rows::{build_rows, FlatRow};
use super::bom_tip::{draw_bom_tooltip, format_bom_tooltip};
use super::HEADER;
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_button, scrollbar, ButtonOptions, ButtonState, ButtonVariant};

const ROW_H: f32 = 26.0;
const SEC_H: f32 = 24.0;
const SUMMARY_H: f32 = 54.0;
const MARGIN: f32 = 16.0;

/// 扁平 BOM 列表视图的交互状态。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BomListState {
    pub scroll: f32,
    pub missing_only: bool,
}

impl BomListState {
    /// 切换“全部原料 / 仅看缺口”筛选并重置滚动位置。
    pub fn toggle_filter(&mut self) -> bool {
        self.missing_only = !self.missing_only;
        self.scroll = 0.0;
        self.missing_only
    }

    /// 响应鼠标滚轮纵向滚动。
    pub fn scroll_by(&mut self, delta: i32, content_h: f32, view_h: f32) {
        let max_scroll = (content_h - view_h).max(0.0);
        self.scroll = (self.scroll + delta as f32 * 28.0).clamp(0.0, max_scroll);
    }
}

pub(super) fn filter_button_rect(size: (f32, f32)) -> Rect {
    Rect::new(
        (size.0 - MARGIN - 116.0).max(MARGIN),
        HEADER + 14.0,
        112.0,
        26.0,
    )
}

pub(super) fn list_viewport(size: (f32, f32)) -> Rect {
    let top = HEADER + SUMMARY_H + 12.0;
    let w = (size.0 - MARGIN * 2.0 - 12.0).max(120.0);
    let h = (size.1 - top - MARGIN).max(60.0);
    Rect::new(MARGIN, top, w, h)
}

fn total_height(rows: &[FlatRow]) -> f32 {
    rows.iter()
        .map(|r| {
            if matches!(r, FlatRow::Section(_)) {
                SEC_H
            } else {
                ROW_H + 3.0
            }
        })
        .sum()
}

pub(super) fn draw_bom_list(
    out: &mut DrawList,
    reg: &ItemRegistry,
    summary: &BomSummary,
    state: &BomListState,
    size: (f32, f32),
    pointer: (f32, f32),
    shift_diff: bool,
) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    draw_summary_bar(out, summary, state, size, pointer);
    let view = list_viewport(size);
    out.fill_rounded(view, rad, tokens.surface_base);
    out.frame_rounded(view, rad, tokens.border_subtle, 1.0);
    let rows = build_rows(summary, state.missing_only);
    let total_h = total_height(&rows);
    let scroll = state.scroll.clamp(0.0, (total_h - view.h).max(0.0));
    let mut y = view.y + 4.0 - scroll;
    let mut hovered = false;
    for row in &rows {
        let h = if matches!(row, FlatRow::Section(_)) {
            SEC_H
        } else {
            ROW_H
        };
        if y + h >= view.y && y <= view.bottom() {
            hovered |= draw_row(out, reg, view, y, row, pointer);
        }
        y += h + if matches!(row, FlatRow::Section(_)) {
            0.0
        } else {
            3.0
        };
    }
    if total_h > view.h {
        let track = Rect::new(view.right() + 3.0, view.y, 8.0, view.h);
        let over = track.contains(pointer.0, pointer.1);
        scrollbar(
            out,
            track,
            scroll as usize,
            total_h as usize,
            view.h as usize,
            over,
        );
    }
    if hovered {
        let tips = format_bom_tooltip(summary, shift_diff);
        draw_bom_tooltip(out, &tips, pointer.0, pointer.1, size);
    }
}

fn draw_summary_bar(
    out: &mut DrawList,
    summary: &BomSummary,
    state: &BomListState,
    size: (f32, f32),
    pointer: (f32, f32),
) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let bar = Rect::new(
        MARGIN,
        HEADER + 6.0,
        (size.0 - MARGIN * 2.0).max(120.0),
        SUMMARY_H,
    );
    out.fill_rounded(bar, rad, tokens.surface_console);
    out.highlight_edge(bar, rad, tokens.border_highlight);
    out.frame_rounded(bar, rad, tokens.border_default, 1.0);
    let (sk, sc) = match summary.craftability {
        Craftability::ReadyDirect => ("ui.bom.status.direct", tokens.func_logistics.fg),
        Craftability::ReadyChain => ("ui.bom.status.chain", tokens.accent_primary.fg),
        Craftability::Missing => ("ui.bom.status.missing", tokens.func_danger.fg),
    };
    out.styled_text(
        bar.x + 10.0,
        bar.y + 8.0,
        tr(sk),
        FONT_TITLE,
        FontStyle::Semibold,
        None,
        sc,
        Align::Left,
    );
    let stations: String = summary
        .stations_required
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let sec = format!("{:.1}", summary.total_time_ms as f64 / 1000.0);
    let energy = summary.total_energy.to_string();
    let cost = tr_args("ui.bom.summary.cost", &[("sec", &sec), ("energy", &energy)]);
    let sub = if stations.is_empty() {
        cost
    } else {
        let st = tr_args("ui.bom.summary.stations", &[("list", &stations)]);
        format!("{st}  |  {cost}")
    };
    out.styled_text(
        bar.x + 10.0,
        bar.y + 30.0,
        sub,
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some((bar.w - 140.0).max(80.0)),
        tokens.text_secondary,
        Align::Left,
    );
    let fbtn = filter_button_rect(size);
    let flabel = tr(if state.missing_only {
        "ui.bom.filter.missing"
    } else {
        "ui.bom.filter.all"
    });
    draw_button(
        out,
        fbtn,
        &flabel,
        &ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: fbtn.contains(pointer.0, pointer.1),
                active: state.missing_only,
                ..ButtonState::default()
            },
            ..ButtonOptions::default()
        },
    );
}

fn draw_row(
    out: &mut DrawList,
    reg: &ItemRegistry,
    view: Rect,
    y: f32,
    row: &FlatRow,
    ptr: (f32, f32),
) -> bool {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    match row {
        FlatRow::Section(title) => {
            out.styled_text(
                view.x + 8.0,
                y + 4.0,
                title,
                FONT_CAPTION,
                FontStyle::Semibold,
                None,
                tokens.accent_primary.fg,
                Align::Left,
            );
            false
        }
        FlatRow::Banner(msg, color) => {
            let r = Rect::new(view.x + 6.0, y, view.w - 12.0, ROW_H);
            out.fill_rounded(r, rad, tokens.surface_elevated);
            out.styled_text(
                r.x + 8.0,
                r.y + 6.0,
                msg,
                FONT_MICRO,
                FontStyle::Regular,
                Some(r.w - 16.0),
                out.look.text(*color),
                Align::Left,
            );
            false
        }
        FlatRow::Item(key, left, right, tone) => {
            let r = Rect::new(view.x + 6.0, y, view.w - 12.0, ROW_H);
            let over = view.contains(ptr.0, ptr.1) && r.contains(ptr.0, ptr.1);
            out.fill_rounded(
                r,
                rad,
                if over {
                    tokens.surface_elevated
                } else {
                    tokens.surface_console
                },
            );
            out.frame_rounded(r, rad, tokens.border_subtle, 1.0);
            if let Some(id) = reg.id(key) {
                let col = Color::rgb(reg.get(id).color);
                out.item(Rect::new(r.x + 4.0, r.y + 3.0, 20.0, 20.0), id, col);
            }
            out.styled_text(
                r.x + 30.0,
                r.y + 6.0,
                left,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((r.w - 140.0).max(40.0)),
                tokens.text_primary,
                Align::Left,
            );
            out.styled_text(
                r.right() - 8.0,
                r.y + 6.0,
                right,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                None,
                out.look.text(*tone),
                Align::Right,
            );
            over
        }
    }
}
