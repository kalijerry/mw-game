//! 制图台界面绘制：展示当前编号地图摘要、锁定徽章、三项操作按钮与关闭按钮。

use super::CartographyScreen;
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::theme::PAD;
use crate::tokens::{FONT_BODY, FONT_CAPTION, FONT_MICRO};
use crate::widgets::ButtonVariant;

impl CartographyScreen {
    /// 将制图台面板绘入 `out`。
    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel(out, self.rect, "制图台", Some(tokens.accent_primary.fg));

        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let card = self.preview_card();
        draw_console_card(out, card, None);

        let v = &self.view;
        let heading = match v.map_id {
            Some(id) => format!("地图 #{id}"),
            None => "请手持编号地图打开制图台".to_owned(),
        };
        out.styled_text(
            card.x + 12.0,
            card.y + 10.0,
            heading,
            FONT_BODY,
            FontStyle::Semibold,
            Some(card.w - 92.0),
            tokens.text_primary,
            Align::Left,
        );
        let badge = if v.locked {
            "已锁定"
        } else {
            "动态更新"
        };
        let badge_color = if v.locked {
            tokens.func_power.fg
        } else {
            tokens.func_logistics.fg
        };
        out.icon(
            Rect::new(card.right() - 78.0, card.y + 11.0, 14.0, 14.0),
            if v.locked {
                IconKind::Lock
            } else {
                IconKind::Unlock
            },
            badge_color,
        );
        out.styled_text(
            card.right() - 10.0,
            card.y + 11.0,
            badge,
            FONT_CAPTION,
            FontStyle::Regular,
            None,
            badge_color,
            Align::Right,
        );

        let pct = (v.explored_pixels as f32 / (128.0 * 128.0) * 100.0).clamp(0.0, 100.0);
        let meta = format!(
            "比例 {}  ·  已探索 {:.0}%  ·  旗帜地标 {}",
            v.scale_text(),
            pct,
            v.banner_count
        );
        out.styled_text(
            card.x + 12.0,
            card.y + 34.0,
            meta,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(card.w - 24.0),
            tokens.text_secondary,
            Align::Left,
        );
        let mats = format!(
            "材料：纸张 {}  ·  空白地图 {}  ·  玻璃板 {}",
            if v.has_paper { "就绪" } else { "缺少" },
            if v.has_empty_map { "就绪" } else { "缺少" },
            if v.has_glass_pane { "就绪" } else { "缺少" },
        );
        out.styled_text(
            card.x + 12.0,
            card.y + 54.0,
            mats,
            FONT_MICRO,
            FontStyle::Regular,
            Some(card.w - 24.0),
            tokens.text_disabled,
            Align::Left,
        );

        let scale_label = match v.next_scale_text() {
            Some(next) => format!("1. 纸张放大（{} → {}）", v.scale_text(), next),
            None => "1. 纸张放大（已达最大 1:16）".to_owned(),
        };
        let specs = [
            (scale_label, IconKind::ArrowUp, v.can_scale_up()),
            (
                "2. 空白地图复制（共享编号动态更新）".to_owned(),
                IconKind::Copy,
                v.can_clone(),
            ),
            (
                "3. 玻璃板锁定（生成冻结副本）".to_owned(),
                IconKind::Lock,
                v.can_lock(),
            ),
        ];
        let btns = self.op_buttons();
        for (i, ((label, icon, enabled), rect)) in specs.into_iter().zip(btns).enumerate() {
            let variant = if i == self.selected && enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            };
            draw_console_button(out, rect, &label, variant, Some(icon), hover(rect), enabled);
        }

        let close = self.close_button();
        draw_console_button(
            out,
            close,
            "关闭 (Esc)",
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            hover(close),
            true,
        );
        out.styled_text(
            self.rect.x + PAD,
            close.y + 6.0,
            "支持快捷键 1 / 2 / 3 执行",
            FONT_MICRO,
            FontStyle::Regular,
            None,
            tokens.text_disabled,
            Align::Left,
        );
    }
}
