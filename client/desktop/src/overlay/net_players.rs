//! 联机 `Tab` 在线玩家表格卡片（E3 浮起表格，从 `net_draw.rs` 拆出）。

use super::net_draw::NetHudState;
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 绘制居中 `Tab` 在线玩家表格卡片（含在线人数和玩家名）。
    pub(super) fn draw_players(
        &self,
        p: &Painter,
        pal: &HudPalette,
        screen: Rect,
        net: &NetHudState,
    ) {
        let rows = net.players.len().max(1) as f32;
        let width = (screen.width() - 32.0).clamp(260.0, 360.0);
        let header_h = 30.0;
        let col_h = 20.0;
        let row_h = 24.0;
        let foot_h = 20.0;
        let height = header_h + col_h + rows * row_h + foot_h + 6.0;
        let rect = Rect::from_center_size(screen.center(), egui::vec2(width, height));
        paint_hud_panel(p, rect, pal, pal.r3, Some(pal.accent));
        p.rect_stroke(
            rect,
            pal.r3,
            Stroke::new(1.0, pal.border_default),
            StrokeKind::Inside,
        );
        let title = tr_args(
            "desk.net.players_title",
            &[("count", &net.players.len().to_string())],
        );
        p.text(
            Pos2::new(rect.left() + 14.0, rect.top() + header_h * 0.5),
            Align2::LEFT_CENTER,
            title,
            semibold_font(p.ctx(), 13.5),
            pal.text_primary,
        );
        if let Some(rtt) = net.self_rtt_ms {
            let badge = ping_label(Some(rtt));
            p.text(
                Pos2::new(rect.right() - 14.0, rect.top() + header_h * 0.5),
                Align2::RIGHT_CENTER,
                badge,
                mono_font(11.5),
                ping_color(pal, Some(rtt)),
            );
        }
        let col_y = rect.top() + header_h;
        p.line_segment(
            [
                Pos2::new(rect.left() + 10.0, col_y),
                Pos2::new(rect.right() - 10.0, col_y),
            ],
            Stroke::new(1.0, pal.border_subtle),
        );
        p.text(
            Pos2::new(rect.left() + 14.0, col_y + col_h * 0.5),
            Align2::LEFT_CENTER,
            tr("desk.net.col_player"),
            FontId::proportional(11.0),
            pal.text_secondary,
        );
        p.text(
            Pos2::new(rect.right() - 14.0, col_y + col_h * 0.5),
            Align2::RIGHT_CENTER,
            tr("desk.net.col_ping"),
            FontId::proportional(11.0),
            pal.text_secondary,
        );
        let mut y = col_y + col_h + 4.0;
        if net.players.is_empty() {
            p.text(
                Pos2::new(rect.center().x, y + row_h * 0.4),
                Align2::CENTER_CENTER,
                tr("desk.net.players_empty"),
                FontId::proportional(12.5),
                pal.text_secondary,
            );
        } else {
            for (idx, (id, name)) in net.players.iter().enumerate() {
                let row_r = Rect::from_min_size(
                    Pos2::new(rect.left() + 8.0, y),
                    egui::vec2(width - 16.0, row_h - 2.0),
                );
                if idx % 2 == 0 {
                    p.rect_filled(row_r, pal.r1, pal.surface_recessed.gamma_multiply(0.55));
                }
                p.circle_filled(
                    Pos2::new(row_r.left() + 10.0, row_r.center().y),
                    3.0,
                    pal.logistics,
                );
                let line = row_name(*id, name);
                p.text(
                    Pos2::new(row_r.left() + 20.0, row_r.center().y),
                    Align2::LEFT_CENTER,
                    line,
                    mono_font(12.5),
                    pal.text_primary,
                );
                let rtt = (net.players.len() == 1)
                    .then_some(net.self_rtt_ms)
                    .flatten();
                p.text(
                    Pos2::new(row_r.right() - 8.0, row_r.center().y),
                    Align2::RIGHT_CENTER,
                    ping_label(rtt),
                    mono_font(11.0),
                    ping_color(pal, rtt),
                );
                y += row_h;
            }
        }
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - foot_h * 0.5),
            Align2::CENTER_CENTER,
            format!("/friends  ·  {}", tr("ui.social.open_btn")),
            FontId::proportional(10.5),
            pal.text_disabled,
        );
    }
}

/// 延迟数值文案（无对端 RTT 数据时显示占位符）。
fn ping_label(rtt_ms: Option<u32>) -> String {
    match rtt_ms {
        Some(ms) => tr_args("desk.net.ping_ms", &[("ms", &ms.to_string())]),
        None => tr("desk.net.ping_unknown"),
    }
}

fn ping_color(pal: &HudPalette, rtt_ms: Option<u32>) -> egui::Color32 {
    match rtt_ms {
        Some(ms) if ms < 80 => pal.logistics,
        Some(ms) if ms < 200 => pal.accent,
        Some(_) => pal.danger,
        None => pal.text_disabled,
    }
}

/// 列表里一行写什么：登记过名字的写名字，没有的退回编号。
fn row_name(id: u64, name: &str) -> String {
    if name.is_empty() {
        tr_args("desk.net.player_row", &[("id", &id.to_string())])
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::row_name;

    #[test]
    fn a_named_player_is_listed_by_name() {
        assert_eq!(row_name(1_000_000, "amy"), "amy");
        assert!(row_name(7, "").contains('7'));
    }
}
