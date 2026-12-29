//! 统计面板表格绘制：支持类别切换、列排序指示与等宽右对齐数值。

use super::{StatsScreen, StatsTab};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::tr;
use crate::tokens::{Radius, FONT_CAPTION, FONT_H2};
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};
use mw_quest::{format_distance_mm, format_duration_ms};

pub(super) fn col_rects(tab: StatsTab, hdr: Rect) -> Vec<Rect> {
    let ratios: &[f32] = match tab {
        StatsTab::General => &[0.62, 0.38],
        StatsTab::Blocks => &[0.36, 0.16, 0.16, 0.16, 0.16],
        StatsTab::Mobs => &[0.52, 0.24, 0.24],
    };
    let mut x = hdr.x;
    let mut out = Vec::with_capacity(ratios.len());
    for (i, &r) in ratios.iter().enumerate() {
        let w = if i + 1 == ratios.len() {
            (hdr.right() - x).max(32.0)
        } else {
            (hdr.w * r).floor()
        };
        out.push(Rect::new(x, hdr.y, w, hdr.h));
        x += w;
    }
    out
}

impl StatsScreen {
    /// 绘制统计面板。
    pub fn draw(&self, size: (f32, f32), out: &mut DrawList) {
        let tokens = out.look.tokens();
        let panel = Self::panel(size);
        let rad = Radius::R3.corners();
        out.skin("panel_menu", panel, |out| {
            out.fill_rounded(panel, rad, tokens.surface_base.with_alpha(244));
            out.frame_rounded(panel, rad, tokens.border_default, 1.5);
        });
        out.styled_text(
            panel.x + 14.0,
            panel.y + 12.0,
            tr("ui.stats.title"),
            FONT_H2,
            FontStyle::Semibold,
            Some((panel.w - 116.0).max(120.0)),
            tokens.text_primary,
            Align::Left,
        );
        let back = Self::back_rect(panel);
        draw_button(
            out,
            back,
            &tr("ui.lab.back"),
            &ButtonOptions {
                variant: ButtonVariant::Ghost,
                state: ButtonState {
                    hover: back.contains(self.pointer.0, self.pointer.1),
                    ..ButtonState::default()
                },
                ..ButtonOptions::default()
            },
        );
        for (i, tab) in StatsTab::all().into_iter().enumerate() {
            let r = Self::tab_rect(panel, i);
            let active = tab == self.tab;
            draw_button(
                out,
                r,
                &tr(tab.title_key()),
                &ButtonOptions {
                    variant: if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    },
                    state: ButtonState {
                        active,
                        hover: r.contains(self.pointer.0, self.pointer.1),
                        ..ButtonState::default()
                    },
                    ..ButtonOptions::default()
                },
            );
        }
        let hdr = Self::header_rect(panel);
        out.fill_rounded(hdr, Radius::R1.corners(), tokens.surface_elevated);
        let cols = col_rects(self.tab, hdr);
        let headers: &[&str] = match self.tab {
            StatsTab::General => &["ui.stats.col.metric", "ui.stats.col.value"],
            StatsTab::Blocks => &[
                "ui.stats.col.block",
                "ui.stats.col.mined",
                "ui.stats.col.placed",
                "ui.stats.col.crafted",
                "ui.stats.col.used",
            ],
            StatsTab::Mobs => &[
                "ui.stats.col.mob",
                "ui.stats.col.killed",
                "ui.stats.col.killed_by",
            ],
        };
        for (i, (r, key)) in cols.iter().zip(headers.iter()).enumerate() {
            let arrow = if self.sort_col == i {
                if self.sort_desc {
                    " v"
                } else {
                    " ^"
                }
            } else {
                ""
            };
            let align = if i == 0 { Align::Left } else { Align::Right };
            let tx = if i == 0 { r.x + 8.0 } else { r.right() - 8.0 };
            out.styled_text(
                tx,
                r.y + 5.0,
                format!("{}{arrow}", tr(key)),
                FONT_CAPTION,
                FontStyle::Semibold,
                Some((r.w - 12.0).max(20.0)),
                tokens.text_primary,
                align,
            );
        }
        let table = Self::table_rect(panel);
        out.fill_rounded(
            table,
            Radius::R1.corners(),
            tokens.surface_hud.with_alpha(200),
        );
        out.frame_rounded(table, Radius::R1.corners(), tokens.border_subtle, 1.0);
        let rows = self.build_rows();
        let vis = Self::visible_rows(panel);
        if rows.is_empty() {
            out.styled_text(
                table.x + table.w * 0.5,
                table.y + table.h * 0.5 - 6.0,
                tr("ui.stats.empty"),
                FONT_CAPTION,
                FontStyle::Regular,
                Some(table.w - 24.0),
                tokens.text_secondary,
                Align::Center,
            );
            return;
        }
        for (vi, row) in rows.iter().skip(self.scroll).take(vis).enumerate() {
            let ry = table.y + vi as f32 * 22.0;
            if vi % 2 == 1 {
                out.fill(
                    Rect::new(table.x + 1.0, ry, table.w - 2.0, 22.0),
                    tokens.surface_elevated.with_alpha(70),
                );
            }
            for (ci, (col, val)) in cols.iter().zip(row.iter()).enumerate() {
                let align = if ci == 0 { Align::Left } else { Align::Right };
                let tx = if ci == 0 {
                    col.x + 8.0
                } else {
                    col.right() - 8.0
                };
                let style = if ci == 0 {
                    FontStyle::Regular
                } else {
                    FontStyle::MonoNumeric
                };
                out.styled_text(
                    tx,
                    ry + 4.0,
                    val.clone(),
                    FONT_CAPTION,
                    style,
                    Some((col.w - 12.0).max(20.0)),
                    tokens.text_primary,
                    align,
                );
            }
        }
    }

    fn build_rows(&self) -> Vec<Vec<String>> {
        match self.tab {
            StatsTab::General => {
                let g = &self.stats.general;
                let mut rows = vec![
                    (
                        tr("ui.stats.play_time"),
                        g.play_time_ms,
                        format_duration_ms(g.play_time_ms),
                    ),
                    (
                        tr("ui.stats.walk"),
                        g.walk_mm,
                        format_distance_mm(g.walk_mm),
                    ),
                    (
                        tr("ui.stats.sprint"),
                        g.sprint_mm,
                        format_distance_mm(g.sprint_mm),
                    ),
                    (
                        tr("ui.stats.swim"),
                        g.swim_mm,
                        format_distance_mm(g.swim_mm),
                    ),
                    (
                        tr("ui.stats.glide"),
                        g.glide_mm,
                        format_distance_mm(g.glide_mm),
                    ),
                    (
                        tr("ui.stats.ride"),
                        g.ride_mm,
                        format_distance_mm(g.ride_mm),
                    ),
                    (tr("ui.stats.jumps"), g.jumps, g.jumps.to_string()),
                    (tr("ui.stats.deaths"), g.deaths, g.deaths.to_string()),
                    (
                        tr("ui.stats.bed_sleeps"),
                        g.bed_sleeps,
                        g.bed_sleeps.to_string(),
                    ),
                    (
                        tr("ui.stats.straw_bed_sleeps"),
                        g.straw_bed_sleeps,
                        g.straw_bed_sleeps.to_string(),
                    ),
                    (tr("ui.stats.trades"), g.trades, g.trades.to_string()),
                ];
                if self.sort_col == 0 {
                    rows.sort_by(|a, b| a.0.cmp(&b.0));
                } else {
                    rows.sort_by_key(|r| r.1);
                }
                if self.sort_desc {
                    rows.reverse();
                }
                rows.into_iter().map(|(k, _, v)| vec![k, v]).collect()
            }
            StatsTab::Blocks => {
                let mut items: Vec<_> = self.stats.blocks.iter().collect();
                items.sort_by(|(ka, a), (kb, b)| match self.sort_col {
                    1 => a.mined.cmp(&b.mined).then_with(|| ka.cmp(kb)),
                    2 => a.placed.cmp(&b.placed).then_with(|| ka.cmp(kb)),
                    3 => a.crafted.cmp(&b.crafted).then_with(|| ka.cmp(kb)),
                    4 => a.used.cmp(&b.used).then_with(|| ka.cmp(kb)),
                    _ => ka.cmp(kb),
                });
                if self.sort_desc {
                    items.reverse();
                }
                items
                    .into_iter()
                    .map(|(k, s)| {
                        vec![
                            k.clone(),
                            s.mined.to_string(),
                            s.placed.to_string(),
                            s.crafted.to_string(),
                            s.used.to_string(),
                        ]
                    })
                    .collect()
            }
            StatsTab::Mobs => {
                let mut items: Vec<_> = self.stats.mobs.iter().collect();
                items.sort_by(|(ka, a), (kb, b)| match self.sort_col {
                    1 => a.killed.cmp(&b.killed).then_with(|| ka.cmp(kb)),
                    2 => a.killed_by.cmp(&b.killed_by).then_with(|| ka.cmp(kb)),
                    _ => ka.cmp(kb),
                });
                if self.sort_desc {
                    items.reverse();
                }
                items
                    .into_iter()
                    .map(|(k, s)| vec![k.clone(), s.killed.to_string(), s.killed_by.to_string()])
                    .collect()
            }
        }
    }
}
