//! 右上角的小地图：北在上，玩家在中间。

use super::hud::HudInfo;
use super::map_draw::{arrow, mini_side, upload};
use super::map_view::MapView;
use super::theme_bridge::{paint_hud_skin, semibold_font, HudPalette};
use super::{Overlay, MINI_PX};
use egui::{Align2, Color32, Painter, Pos2, Rect};
use mw_ui::i18n::tr;

impl Overlay {
    /// 小地图：右上角，北在上，玩家在中间。统一 E1 微圆角框与四方位刻度。
    pub(super) fn draw_minimap(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        pal: &HudPalette,
        info: &HudInfo,
        stage: &mut mw_hudlayout::Stage,
    ) -> f32 {
        let screen = ctx.content_rect();
        let side = mini_side(screen.height());
        let rect = Rect::from_min_size(
            Pos2::new(screen.right() - side - 12., 12.),
            egui::vec2(side, side),
        );
        let frame = rect.expand(3.);
        stage.reserve(
            "minimap",
            mw_hudlayout::Layer::Hud,
            super::stage::to_layout(frame),
        );
        paint_hud_skin(
            p,
            frame,
            pal,
            info.skin.as_deref(),
            "minimap_frame",
            pal.r1,
            None,
        );
        {
            let g = &mut *self.gfx.borrow_mut();
            let center = (info.pos.x, info.pos.z);
            if let Some(img) = g.mini_map.follow(&self.cache, center) {
                upload(ctx, &mut g.mini, "mw-minimap", img);
            }
            if let Some(t) = &g.mini {
                p.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        let center = (info.pos.x, info.pos.z);
        let per_block = side / MINI_PX as f32;
        let view = MapView::new(center, info.pos.y, rect, rect.center(), per_block);
        self.draw_map_layers(p, &view, pal);
        arrow(p, rect.center(), info.yaw, 7.);
        // 四方位刻度：正北暖铜强调。
        let card = semibold_font(p.ctx(), 10.5);
        p.text(
            Pos2::new(rect.center().x, rect.top() + 2.0),
            Align2::CENTER_TOP,
            tr("desk.map.north"),
            card.clone(),
            pal.accent,
        );
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 2.0),
            Align2::CENTER_BOTTOM,
            tr("desk.map.south"),
            card.clone(),
            pal.text_secondary,
        );
        p.text(
            Pos2::new(rect.left() + 3.0, rect.center().y),
            Align2::LEFT_CENTER,
            tr("desk.map.west"),
            card.clone(),
            pal.text_secondary,
        );
        p.text(
            Pos2::new(rect.right() - 3.0, rect.center().y),
            Align2::RIGHT_CENTER,
            tr("desk.map.east"),
            card,
            pal.text_secondary,
        );
        let below = Pos2::new(frame.center().x, frame.bottom() + 3.);
        self.draw_map_info(p, pal, info, below) + 6.
    }
}
