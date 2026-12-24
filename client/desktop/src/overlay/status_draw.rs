//! 左下角状态微胶囊与右上角整合仪表胶囊：统一 `HudPalette` 令牌与等宽数字。

use super::hud::HudInfo;
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_skin, semibold_font, HudPalette};
use super::Overlay;
use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_player::CruiseLimit;
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 右上角小地图下方的整合仪表胶囊（等宽 XYZ + 群系 + 昼夜时钟），取代多块零散条。
    pub(super) fn draw_map_dash(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        y: f32,
        info: &HudInfo,
        include_coords: bool,
    ) -> f32 {
        let screen = from_layout(stage.screen());
        let phase = if self.clock.is_day() {
            "desk.hud.day"
        } else {
            "desk.hud.night"
        };
        let clock_raw = format!("{} {}", self.clock.text(), tr(phase));
        let clock_txt = if self.clock.frozen() {
            tr_args("desk.hud.clock_frozen", &[("clock", &clock_raw)])
        } else {
            clock_raw
        };
        let coords_txt = format!("{:.0}  {:.0}  {:.0}", info.pos.x, info.pos.y, info.pos.z);
        let pad_x = 8.0;
        let pad_y = 4.0;
        let g_coords =
            include_coords.then(|| p.layout_no_wrap(coords_txt, mono_font(12.5), pal.text_primary));
        let g_biome = (include_coords && !info.biome.is_empty()).then(|| {
            p.layout_no_wrap(
                info.biome.to_owned(),
                FontId::proportional(11.5),
                pal.text_secondary,
            )
        });
        let g_clock = p.layout_no_wrap(clock_txt, mono_font(12.0), pal.text_primary);

        let mut w = g_clock.size().x + 14.0;
        if let Some(gc) = &g_coords {
            w = w.max(gc.size().x);
        }
        if let Some(gb) = &g_biome {
            w = w.max(gb.size().x);
        }
        let w = w + pad_x * 2.0;
        let mut h = pad_y * 2.0 + g_clock.size().y;
        if let Some(gc) = &g_coords {
            h += gc.size().y + 2.0;
        }
        if let Some(gb) = &g_biome {
            h += gb.size().y + 2.0;
        }
        let outer = Rect::from_min_size(Pos2::new(screen.right() - 12.0 - w, y), egui::vec2(w, h));
        paint_hud_skin(
            p,
            outer,
            pal,
            info.skin.as_deref(),
            "panel_hud",
            pal.r1,
            None,
        );

        let mut cy = outer.top() + pad_y;
        if let Some(gc) = g_coords {
            let h_c = gc.size().y;
            p.galley(
                Pos2::new(outer.right() - pad_x - gc.size().x, cy),
                gc,
                pal.text_primary,
            );
            cy += h_c + 2.0;
        }
        if let Some(gb) = g_biome {
            let h_b = gb.size().y;
            p.galley(
                Pos2::new(outer.right() - pad_x - gb.size().x, cy),
                gb,
                pal.text_secondary,
            );
            cy += h_b + 2.0;
        }
        let day_dot = if self.clock.is_day() {
            pal.power
        } else {
            pal.vault
        };
        let clock_cy = cy + g_clock.size().y * 0.5;
        p.circle_filled(
            Pos2::new(outer.right() - pad_x - g_clock.size().x - 8.0, clock_cy),
            3.0,
            day_dot,
        );
        p.galley(
            Pos2::new(outer.right() - pad_x - g_clock.size().x, cy),
            g_clock,
            pal.text_primary,
        );

        stage.reserve("clock", Layer::Hud, to_layout(outer));
        let next_y = outer.bottom() + 5.0;
        self.draw_net_badge(p, stage, pal, screen, next_y)
    }

    /// 左下角语义微胶囊状态组（模式/飞行/疾跑/饥饿告警/速度倍率/巡航限速）。
    pub(super) fn draw_status(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        info: &HudInfo,
    ) {
        if let Some(model) = &info.vehicle_hud {
            let _ = self.draw_vehicle_hud(p, stage, pal, model);
        } else {
            let _ = self.draw_dash(p, stage, pal, &info.dash);
        }
        let screen = from_layout(stage.screen());
        let mut pills: Vec<(String, Color32)> = vec![(
            if info.creative {
                tr("desk.hud.mode_creative")
            } else {
                tr("desk.hud.mode_survival")
            },
            if info.creative {
                pal.accent
            } else {
                pal.text_primary
            },
        )];
        if info.flying {
            pills.push((tr("desk.hud.flying"), pal.process));
        }
        if info.sprinting {
            pills.push((tr("desk.hud.sprinting"), pal.logistics));
        }
        if let Some(h) = info.hunger.as_ref().filter(|h| h.max > 0) {
            if h.bar == 0 {
                pills.push((tr("desk.hud.starving"), pal.danger));
            } else if h.bar <= 6 {
                pills.push((tr("desk.hud.hungry_no_sprint"), pal.power));
            }
            if h.eating > 0.0 {
                pills.push((tr("desk.hud.eating"), pal.accent));
            }
        }
        if (info.speed_scale - 1.).abs() > 1e-3 {
            pills.push((
                tr_args(
                    "desk.hud.speed_scale",
                    &[("scale", &info.speed_scale.to_string())],
                ),
                pal.process,
            ));
        }
        if let Some((speed, auto, limit)) = info.cruise {
            let key = if auto {
                "desk.hud.cruise_auto"
            } else {
                "desk.hud.cruise"
            };
            pills.push((
                tr_args(key, &[("speed", &format!("{speed:.0}"))]),
                pal.process,
            ));
            match limit {
                Some(CruiseLimit::Loading) => {
                    pills.push((tr("desk.hud.cruise_loading"), pal.power))
                }
                Some(CruiseLimit::Obstacle) => {
                    pills.push((tr("desk.hud.cruise_obstacle"), pal.danger))
                }
                None => {}
            }
        }

        let gap = 4.0;
        let pad_x = 7.0;
        let pad_y = 2.5;
        let galleys: Vec<_> = pills
            .into_iter()
            .map(|(txt, c)| (p.layout_no_wrap(txt, semibold_font(p.ctx(), 12.0), c), c))
            .collect();
        let total_w: f32 = galleys
            .iter()
            .map(|(g, _)| g.size().x + pad_x * 2.0)
            .sum::<f32>()
            + gap * (galleys.len().saturating_sub(1) as f32);
        let h = galleys
            .iter()
            .map(|(g, _)| g.size().y)
            .fold(14.0_f32, f32::max)
            + pad_y * 2.0;
        let want = Rect::from_min_size(
            Pos2::new(screen.left() + 12.0, screen.bottom() - 12.0 - h),
            egui::vec2(total_w, h),
        );
        let placed = from_layout(stage.place("status", Layer::Info, to_layout(want), Shift::Up));
        let mut x = placed.left();
        for (g, c) in galleys {
            let pw = g.size().x + pad_x * 2.0;
            let pill = Rect::from_min_size(Pos2::new(x, placed.top()), egui::vec2(pw, h));
            paint_hud_skin(
                p,
                pill,
                pal,
                info.skin.as_deref(),
                "panel_hud",
                pal.r1,
                None,
            );
            p.rect_stroke(
                pill,
                pal.r1,
                Stroke::new(1.0, c.gamma_multiply(0.35)),
                egui::StrokeKind::Inside,
            );
            p.galley(Pos2::new(pill.left() + pad_x, pill.top() + pad_y), g, c);
            x = pill.right() + gap;
        }
    }
}
