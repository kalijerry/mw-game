//! 无障碍实时音效字幕叠层：在屏幕右下角展示简明中文描述与 `<` / `>` 左右声源方位指示。

use super::theme_bridge::{paint_hud_skin, HudPalette};
use super::{HudInfo, Overlay};
use egui::{Color32, FontId, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Shift, Stage};

impl Overlay {
    /// 绘制右下角实时音效字幕队列；关闭开关或无条目时零绘制。
    pub(super) fn draw_subtitles(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        screen: Rect,
        info: &HudInfo,
    ) {
        let entries = self.sfx.subtitles();
        if entries.is_empty() {
            return;
        }
        let pad = egui::vec2(8.0, 4.0);
        let gap = 4.0;
        let mut cursor_y = screen.bottom() - 12.0;
        if let Some(hint) = info.prompt_hint.as_deref() {
            let g = p.layout_no_wrap(
                hint.to_owned(),
                FontId::proportional(12.0),
                pal.text_secondary,
            );
            cursor_y -= g.size().y + super::goal::LABEL_PAD.y * 2.0 + 6.0;
        }
        // 最新一条排在最靠近底边的位置。
        const SLOT_IDS: [&str; 6] = [
            "subtitle_0",
            "subtitle_1",
            "subtitle_2",
            "subtitle_3",
            "subtitle_4",
            "subtitle_5",
        ];
        let mut slot = 0usize;
        for entry in entries.iter().rev() {
            let alpha = entry.alpha(info.reduced_motion);
            if alpha <= 0.01 {
                continue;
            }
            let text = entry.dir.format(&entry.text);
            let fg = fade_color(pal.text_primary, alpha);
            let galley = p.layout_no_wrap(text, FontId::proportional(12.5), fg);
            let sz = galley.size() + pad * 2.0;
            let want_rect =
                Rect::from_min_size(Pos2::new(screen.right() - 12.0 - sz.x, cursor_y - sz.y), sz);
            let placed = super::stage::from_layout(stage.place(
                SLOT_IDS.get(slot).copied().unwrap_or("subtitle_extra"),
                Layer::Info,
                super::stage::to_layout(want_rect),
                Shift::Up,
            ));
            slot += 1;
            let faded_pal = HudPalette {
                surface_hud: fade_color(pal.surface_hud, alpha),
                border_default: fade_color(pal.border_default, alpha),
                border_highlight: fade_color(pal.border_highlight, alpha),
                ..*pal
            };
            paint_hud_skin(
                p,
                placed,
                &faded_pal,
                info.skin.as_deref(),
                "panel_hud",
                pal.r1,
                None,
            );
            p.galley(placed.min + pad, galley, fg);
            cursor_y = placed.top() - gap;
            if cursor_y < screen.top() + 48.0 {
                break;
            }
        }
    }
}

fn fade_color(c: Color32, alpha: f32) -> Color32 {
    let a = ((c.a() as f32) * alpha.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Channel, Play, Sound, Space, SubtitleDir, Surface};

    fn raw() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0))),
            ..Default::default()
        }
    }

    #[test]
    fn subtitle_overlay_draws_directional_captions_without_panic() {
        let mut overlay = Overlay::new(None);
        let mut s = mw_ui::Settings::default();
        s.audio.subtitles = true;
        overlay.sfx.apply_settings(&s);
        let right = Play {
            sound: Some(Sound::Blast),
            id: "base:blast.near".into(),
            key: "blast.near".into(),
            channel: Channel::Blocks,
            file: None,
            at: Some([8.0, 64.0, 0.0]),
            volume: 0.9,
            pitch: 1.0,
            space: Space {
                positioned: true,
                dir: [1.0, 0.0, 0.0],
                distance: 8.0,
                ..Space::default()
            },
        };
        let left = Play {
            sound: Some(Sound::Step(Surface::Stone)),
            id: "base:step.stone".into(),
            key: "step.stone".into(),
            channel: Channel::Movement,
            file: None,
            at: Some([-6.0, 64.0, 0.0]),
            volume: 0.7,
            pitch: 1.0,
            space: Space {
                positioned: true,
                dir: [-1.0, 0.0, 0.0],
                distance: 6.0,
                ..Space::default()
            },
        };
        assert_eq!(SubtitleDir::from_play(&right), SubtitleDir::Right);
        assert_eq!(SubtitleDir::from_play(&left), SubtitleDir::Left);
        overlay
            .sfx
            .record_subtitle_plays_for_test(vec![left, right], 16);
        assert_eq!(overlay.sfx.subtitles().len(), 2);

        let game = crate::test_world::standing();
        let ui = crate::gameui::GameUi::new(s).unwrap();
        let info = crate::voxel_app::hud_info(&game, &ui, None, ("", 16.0, None), false);
        let ctx = egui::Context::default();
        let out = ctx.run_ui(raw(), |root| {
            let p = root.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                "mw-sub-test".into(),
            ));
            let screen = root.ctx().content_rect();
            let hotbar = Rect::from_min_size(Pos2::new(400.0, 660.0), egui::vec2(360.0, 48.0));
            let mut stage = super::super::stage::hud_stage(screen, hotbar, &info);
            overlay.draw_subtitles(
                &p,
                &mut stage,
                &HudPalette::for_look(info.look),
                screen,
                &info,
            );
        });
        assert!(!out.shapes.is_empty());
    }
}
