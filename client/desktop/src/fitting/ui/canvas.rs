//! 预览画布。绘制与拾取共用同一机位和深度。
use super::Window;
use egui::{vec2, Align2, Color32, FontId, Rect, TextureOptions, Ui};
use mw_ui::i18n::tr;

impl Window {
    pub(super) fn canvas(&mut self, ui: &mut Ui, rect: Rect) {
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 8., Color32::from_rgb(26, 37, 47));
        let Some(room) = &mut self.room else { return };
        let mut yaw = room.yaw;
        let mut zoom = room.zoom;
        if response.dragged() {
            yaw += response.drag_delta().x * 0.013;
        }
        if response.hovered() {
            zoom *= ui.input(|i| (0.002 * i.smooth_scroll_delta.y).exp());
        }
        room.camera(yaw, zoom);
        let h = (rect.height() - 48.).min(rect.width() * 1.25).max(1.);
        let target = Rect::from_center_size(rect.center(), vec2(0.8 * h, h));
        if let Some(editor) = &mut room.editor {
            if let Some(pos) = response
                .interact_pointer_pos()
                .filter(|&p| response.clicked() && target.contains(p))
            {
                editor.selection.click = Some(egui::pos2(
                    (pos.x - target.left()) / target.width(),
                    (pos.y - target.top()) / target.height(),
                ));
            }
        }
        let now = ui.input(|i| i.time);
        let elapsed = self.painted.map_or(0., |last| now - last);
        if self.painted.is_none() || elapsed >= 1. / 30. {
            let pixels = room.picture(self.motion, elapsed as f32);
            if let Some(image) = &mut self.image {
                image.set_partial([0, 0], pixels, TextureOptions::NEAREST);
            } else {
                self.image = Some(ui.ctx().load_texture(
                    "fitting",
                    pixels,
                    TextureOptions::NEAREST,
                ));
            }
            self.painted = Some(now);
        }
        if let Some(image) = &self.image {
            painter.image(
                image.id(),
                target,
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        if let Some(area) = room.editor.as_ref().and_then(|e| e.selection.bounds) {
            let corner = |p: egui::Pos2| target.min + p.to_vec2() * target.size();
            let bounds = Rect::from_min_max(corner(area.min), corner(area.max)).expand(3.);
            let painter = painter.with_clip_rect(target);
            for (width, color) in [(3., Color32::BLACK), (1., Color32::from_rgb(118, 235, 214))] {
                painter.rect_stroke(bounds, 2., (width, color), egui::StrokeKind::Middle);
            }
        }
        let title = match room.author(room.selected()) {
            Some(author) => format!(
                "{}  ·  {}",
                room.label(),
                mw_ui::i18n::tr_args("desk.model_pack.author", &[("author", author)])
            ),
            None => room.label(),
        };
        painter.text(
            rect.center_top() + vec2(0., 8.),
            Align2::CENTER_TOP,
            title,
            FontId::monospace(14.),
            Color32::from_rgb(180, 225, 216),
        );
        painter.text(
            rect.center_bottom() - vec2(0., 8.),
            Align2::CENTER_BOTTOM,
            tr(if room.editor.is_some() {
                "desk.fitting.pick"
            } else {
                "desk.fitting.hint"
            }),
            FontId::proportional(13.),
            Color32::from_gray(211),
        );
    }
}
