//! 联机页右侧的局域网世界列表：宿主把听到的世界交进来，点一个就用填着的用户名进去。

use super::action::TitleAction;
use super::connect::{ConnectPage, ADDR, FOCUS_LAN, NAME};
use super::Title;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};
use crate::widgets::draw_focus_ring;

/// 局域网里听到的一个世界。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanEntry {
    /// 填进地址栏的地址。
    pub addr: String,
    /// 列表里显示的名字。
    pub label: String,
}

/// 最多列几个。
const ROWS: usize = 6;
const ROW: f32 = 40.0;
pub(super) const SIDE: f32 = 220.0;

impl Title {
    /// 是否停在联机页。宿主只在这时去听局域网广播。
    pub fn on_connect_page(&self) -> bool {
        self.in_connect
    }

    /// 换上现在听到的局域网世界。
    pub fn set_lan_worlds(&mut self, worlds: Vec<LanEntry>) {
        self.connect.set_lan(worlds);
    }
}

impl ConnectPage {
    pub(super) fn set_lan(&mut self, mut worlds: Vec<LanEntry>) {
        worlds.truncate(ROWS);
        self.found = worlds;
        if self.focus >= FOCUS_LAN + self.found.len() {
            self.focus = ADDR;
        }
    }

    /// 列表占的横向空间，没有世界时不占。
    pub(super) fn lan_width(&self) -> f32 {
        if self.found.is_empty() {
            0.0
        } else {
            SIDE + 8.0
        }
    }

    pub(super) fn lan_row(&self, i: usize) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.right() + 8.0 + 8.0,
            p.y + 36.0 + i as f32 * (ROW + 4.0),
            SIDE - 16.0,
            ROW,
        )
    }

    /// 填上地址；用户名已经有了就直接进。
    pub(super) fn pick_lan(&mut self, i: usize) -> Vec<TitleAction> {
        let Some(world) = self.found.get(i) else {
            return vec![];
        };
        self.fields[ADDR] = world.addr.clone();
        if self.fields[NAME].trim().is_empty() {
            self.focus = NAME;
            self.error_key = Some("ui.title.connect_err_name");
            return vec![];
        }
        self.submit(false)
    }

    pub(super) fn draw_lan(&self, out: &mut DrawList, privacy: bool) {
        if self.found.is_empty() {
            return;
        }
        let tokens = out.look.tokens();
        let radius = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };
        let p = self.panel_rect();
        let side = Rect::new(p.right() + 8.0, p.y, SIDE, p.h);
        out.fill_rounded(side, radius, tokens.surface_base);
        out.frame_rounded(side, radius, tokens.border_default, 1.5);
        let text = |out: &mut DrawList, x, y, value: &str, size, color| {
            let style = FontStyle::Regular;
            let width = Some(SIDE - 32.0);
            out.styled_text(
                x,
                y,
                value.to_owned(),
                size,
                style,
                width,
                color,
                Align::Left,
            );
        };
        let title = crate::i18n::tr("ui.title.connect_lan");
        text(
            out,
            side.x + PAD,
            p.y + 12.0,
            &title,
            FONT_BODY,
            tokens.text_primary,
        );
        for (i, world) in self.found.iter().enumerate() {
            let r = self.lan_row(i);
            let hover = r.contains(self.pointer.0, self.pointer.1);
            let fill = if hover {
                tokens.surface_elevated
            } else {
                tokens.surface_recessed
            };
            out.fill_rounded(r, radius, fill);
            out.frame_rounded(r, radius, tokens.border_subtle, 1.0);
            text(
                out,
                r.x + 8.0,
                r.y + 6.0,
                &world.label,
                FONT_BODY,
                tokens.text_primary,
            );
            let addr_color = tokens.text_secondary;
            let addr_shown = crate::privacy::mask_addr(privacy, &world.addr);
            text(
                out,
                r.x + 8.0,
                r.y + 23.0,
                &addr_shown,
                FONT_CAPTION,
                addr_color,
            );
            if self.focus == FOCUS_LAN + i {
                draw_focus_ring(out, r);
            }
        }
    }
}
