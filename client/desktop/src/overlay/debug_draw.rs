//! F3 调试卡片：由零散逐行标签整合为单块紧凑 E1 卡片（分区展示帧率与渲染 / 位置与朝向 / 世界与环境）。

use super::hud::{facing, HudInfo};
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{Align2, Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    pub(super) fn draw_debug(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        let screen = from_layout(stage.screen());
        if screen.width() < 120.0 || screen.height() < 60.0 {
            return;
        }
        let sections = self.debug_sections(info);
        let pad_x = 10.0;
        let pad_y = 7.0;
        let row_h = 15.0;
        let sec_gap = 6.0;
        let max_w = (screen.width() * 0.48).clamp(180.0, 390.0);

        let mut content_w = 160.0_f32;
        let mut total_h = pad_y * 2.0;
        for (si, (header, rows)) in sections.iter().enumerate() {
            if si > 0 {
                total_h += sec_gap;
            }
            if !header.is_empty() {
                let g = p.layout_no_wrap(header.clone(), semibold_font(p.ctx(), 11.0), pal.accent);
                content_w = content_w.max(g.size().x);
                total_h += 14.0;
            }
            for row in rows {
                let g = p.layout_no_wrap(row.clone(), mono_font(11.5), pal.text_primary);
                content_w = content_w.max(g.size().x);
                total_h += row_h;
            }
        }
        let card_w = (content_w + pad_x * 2.0).min(max_w);
        let want = Rect::from_min_size(Pos2::new(12.0, 12.0), egui::vec2(card_w, total_h));
        let card = from_layout(stage.place("debug", Layer::Info, to_layout(want), Shift::Down));
        paint_hud_panel(p, card, pal, pal.r1, Some(pal.accent));

        let clip = p.with_clip_rect(card.shrink(2.0));
        let mut y = card.top() + pad_y;
        for (si, (header, rows)) in sections.iter().enumerate() {
            if si > 0 {
                clip.line_segment(
                    [
                        Pos2::new(card.left() + pad_x, y + 2.5),
                        Pos2::new(card.right() - pad_x, y + 2.5),
                    ],
                    Stroke::new(1.0, pal.border_subtle),
                );
                y += sec_gap;
            }
            if !header.is_empty() {
                clip.text(
                    Pos2::new(card.left() + pad_x, y),
                    Align2::LEFT_TOP,
                    header.as_str(),
                    semibold_font(clip.ctx(), 11.0),
                    pal.accent,
                );
                y += 14.0;
            }
            for row in rows {
                clip.text(
                    Pos2::new(card.left() + pad_x, y),
                    Align2::LEFT_TOP,
                    row,
                    mono_font(11.5),
                    pal.text_primary,
                );
                y += row_h;
            }
        }
    }

    pub(super) fn debug_sections(&self, info: &HudInfo) -> Vec<(String, Vec<String>)> {
        let xyz = if self.privacy {
            format!(
                "XYZ  {}  {}  {}",
                mw_ui::privacy::HIDDEN_COORDS,
                mw_ui::privacy::HIDDEN_COORDS,
                mw_ui::privacy::HIDDEN_COORDS
            )
        } else {
            format!(
                "XYZ  {:.2}  {:.2}  {:.2}",
                info.pos.x, info.pos.y, info.pos.z
            )
        };
        if self.debug_brief {
            return vec![(
                String::new(),
                vec![
                    format!("mw-game {}", info.build),
                    format!("{:.0} FPS", info.fps),
                    xyz,
                ],
            )];
        }
        let (cx, cz) = (
            (info.pos.x / 16.).floor() as i64,
            (info.pos.z / 16.).floor() as i64,
        );
        let render = vec![
            format!("mw-game {}  ·  {:.0} FPS", info.build, info.fps),
            tr_args(
                "desk.hud.dbg_frame",
                &[
                    ("ms", &format!("{:.2}", info.frame_ms)),
                    (
                        "gpu",
                        &info.gpu_ms.map_or("—".into(), |m| format!("{m:.2} ms")),
                    ),
                    (
                        "present",
                        if info.present.is_empty() {
                            "—"
                        } else {
                            info.present
                        },
                    ),
                ],
            ),
        ];
        let pos = vec![
            xyz,
            tr_args(
                "desk.hud.dbg_block",
                &[
                    (
                        "x",
                        &mw_ui::privacy::mask_text(self.privacy, info.pos.x.floor().to_string()),
                    ),
                    (
                        "y",
                        &mw_ui::privacy::mask_text(self.privacy, info.pos.y.floor().to_string()),
                    ),
                    (
                        "z",
                        &mw_ui::privacy::mask_text(self.privacy, info.pos.z.floor().to_string()),
                    ),
                    ("cx", &mw_ui::privacy::mask_axis(self.privacy, cx)),
                    ("cz", &mw_ui::privacy::mask_axis(self.privacy, cz)),
                ],
            ),
            tr_args(
                "desk.hud.dbg_facing",
                &[
                    ("dir", &facing(info.yaw)),
                    (
                        "yaw",
                        &format!("{:.0}", info.yaw.to_degrees().rem_euclid(360.)),
                    ),
                    ("pitch", &format!("{:.0}", -info.pitch.to_degrees())),
                ],
            ),
            tr_args(
                "desk.hud.dbg_speed",
                &[("speed", &format!("{:.1}", info.speed))],
            ),
        ];
        let mut world = vec![
            tr_args(
                "desk.hud.dbg_chunks",
                &[
                    ("loaded", &info.loaded.to_string()),
                    ("meshes", &info.meshes.to_string()),
                ],
            ),
            tr_args(
                "desk.hud.dbg_explored",
                &[("n", &self.cache.len().to_string())],
            ),
        ];
        world.extend(info.extra.iter().cloned());
        vec![
            (tr("desk.hud.dbg_sec_render"), render),
            (tr("desk.hud.dbg_sec_pos"), pos),
            (tr("desk.hud.dbg_sec_world"), world),
        ]
    }
}
