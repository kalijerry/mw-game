//! 全屏地图顶栏的一键隐私开关按钮（与右侧路标栏解耦，减少并发冲突）。

use super::theme_bridge::{semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Area, Id, Order, Pos2, Rect, Stroke, StrokeKind};
use mw_ui::i18n::tr;

impl Overlay {
    /// 取出并清除本帧点击「隐私：开/关」按钮产生的切换请求。
    pub(crate) fn take_privacy_toggle(&self) -> bool {
        self.privacy_toggle.replace(false)
    }

    /// 在全屏地图顶栏右侧绘制一键隐私切换胶囊（位于比例尺左侧）。
    pub(super) fn draw_map_privacy_button(
        &self,
        ctx: &egui::Context,
        p: &egui::Painter,
        top_bar: Rect,
        pal: &HudPalette,
        scale_w: f32,
    ) {
        let label = tr(if self.privacy {
            "ui.privacy.hide"
        } else {
            "ui.privacy.show"
        });
        let font = semibold_font(ctx, 11.0);
        let text_w = p
            .layout_no_wrap(label.clone(), font.clone(), pal.text_primary)
            .size()
            .x;
        let btn_w = (text_w + 16.0).max(68.0);
        let btn_h = (top_bar.height() - 6.0).clamp(18.0, 24.0);
        let right = top_bar.right() - 10.0 - scale_w - 12.0;
        if right - btn_w < top_bar.left() + 180.0 {
            self.privacy_rect.set(None);
            return;
        }
        let rect = Rect::from_min_size(
            Pos2::new(right - btn_w, top_bar.center().y - btn_h * 0.5),
            egui::vec2(btn_w, btn_h),
        );
        self.privacy_rect.set(Some(rect));
        Area::new(Id::new("mw-map-privacy-btn"))
            // 同一层的 Area 会先于 HUD 画笔合成，和侧栏一样放在地图上方。
            .order(Order::Tooltip)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(rect.size());
                let resp = ui.allocate_rect(rect, egui::Sense::click());
                let (fill, border, ink) = if self.privacy {
                    (pal.accent, pal.accent, pal.text_on_accent)
                } else if resp.hovered() {
                    (pal.surface_recessed, pal.accent, pal.text_primary)
                } else {
                    (pal.surface_recessed, pal.border_subtle, pal.text_secondary)
                };
                ui.painter().rect_filled(rect, pal.r1, fill);
                ui.painter().rect_stroke(
                    rect,
                    pal.r1,
                    Stroke::new(1.0, border),
                    StrokeKind::Inside,
                );
                ui.painter()
                    .text(rect.center(), Align2::CENTER_CENTER, label, font, ink);
                if resp.clicked() {
                    self.privacy_toggle.set(true);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::map_menu::{Act, Menu, Page, Spot};
    use mw_ui::settings::MapInfo;

    #[test]
    fn privacy_mode_propagates_and_masks_info_debug_and_copy_toast_only() {
        let mut o = Overlay::new(None);
        let s = mw_ui::Settings {
            privacy_mode: true,
            ..mw_ui::Settings::default()
        };
        o.apply_settings(&s);
        assert!(o.privacy);

        // 信息栏坐标脱敏。
        let info = super::super::tests_minimap::info_at(glam::DVec3::new(12.5, 70.0, -34.5));
        assert_eq!(o.info_lines(&info, MapInfo::default()), ["•••, •••, •••"]);
        o.privacy = false;
        assert_eq!(o.info_lines(&info, MapInfo::default()), ["12, 70, -35"]);
        o.privacy = true;

        // F3 调试卡坐标脱敏。
        let sections = o.debug_sections(&info);
        let flat: String = sections
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!flat.contains("12.50"));
        assert!(!flat.contains("-34.50"));
        assert!(flat.contains("•••"));

        // 右键菜单复制提示脱敏，但剪贴板仍拿到真实坐标。
        o.map.open_at_player();
        *o.map_menu.open.borrow_mut() = Some(Menu {
            at: Pos2::new(100.0, 100.0),
            spot: Spot {
                x: 12,
                z: -35,
                ground: Some(70),
                y: 70,
            },
            page: Page::Ground,
        });
        o.map_menu.acts.borrow_mut().push(Act::Copy([12, 70, -35]));
        let out = o.apply_map_menu();
        let note = out.note.expect("copy toast");
        assert!(!note.contains("12"));
        assert!(!note.contains("-35"));
        assert!(note.contains("•••"));
        assert_eq!(o.clipboard.as_deref(), Some("12 70 -35"));
    }

    #[test]
    fn privacy_button_draws_above_the_map_header_and_clicks_once() {
        use egui::{Event, PointerButton, RawInput, Shape};

        let ctx = egui::Context::default();
        let mut o = Overlay::new(None);
        o.map.open_at_player();
        let info = super::super::tests_minimap::info_at(glam::DVec3::ZERO);
        let pal = HudPalette::for_look(info.look);
        let draw = |o: &Overlay, time, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800., 500.))),
                time: Some(time),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| o.draw(ui.ctx(), &info)).shapes
        };
        // 首帧测量 Area，待渐显结束后检查最终合成顺序。
        draw(&o, 0., vec![]);
        for (time, privacy, ink) in [
            (0.2, false, pal.text_secondary),
            (0.3, true, pal.text_on_accent),
        ] {
            o.privacy = privacy;
            let shapes = draw(&o, time, vec![]);
            let rect = o.privacy_rect.get().unwrap();
            let mut header_drawn = false;
            let mut label_color = None;
            for clipped in shapes {
                match clipped.shape {
                    Shape::Rect(r) if r.fill == pal.surface_hud && r.rect.contains_rect(rect) => {
                        header_drawn = true;
                    }
                    Shape::Text(t) if rect.contains(t.pos) => {
                        assert!(header_drawn, "顶栏背景遮住了隐私按钮");
                        label_color = Some(t.galley.job.sections[0].format.color);
                    }
                    _ => {}
                }
            }
            assert_eq!(label_color, Some(ink));
        }

        let pos = o.privacy_rect.get().unwrap().center();
        draw(&o, 0.4, vec![Event::PointerMoved(pos)]);
        for (time, pressed) in [(0.5, true), (0.6, false)] {
            let event = Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            draw(&o, time, vec![event]);
        }
        assert!(o.take_privacy_toggle());
        assert!(!o.take_privacy_toggle());
    }
}
