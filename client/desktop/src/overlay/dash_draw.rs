//! 坐在载具上时快捷栏上方的几行字与遥测/告警着色，见 `voxel_app::dash`。
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Stage};

/// 每行多高。
const LINE: f32 = 22.;
/// 最多同时排多少行仪表盘文字。
const NAMES: [&str; 8] = [
    "dash_0", "dash_1", "dash_2", "dash_3", "dash_4", "dash_5", "dash_6", "dash_7",
];

/// 仪表盘单行文字的显示语气。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DashTone {
    /// 常规读数与按键提示。
    #[default]
    Normal,
    /// 飞行/航海/气动遥测行。
    Telemetry,
    /// 需要注意的提示（缺电、进水等）。
    Caution,
    /// 失速/倾覆告警。
    Alert,
}

/// 仪表盘单行显示内容与配色语气。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DashLine {
    /// 已本地化的显示文本。
    pub text: String,
    /// 配色语气。
    pub tone: DashTone,
}

impl DashLine {
    /// 构造常规文字行。
    #[must_use]
    pub fn normal(text: String) -> Self {
        Self {
            text,
            tone: DashTone::Normal,
        }
    }

    /// 构造指定语气的文字行。
    #[must_use]
    pub fn with_tone(text: String, tone: DashTone) -> Self {
        Self { text, tone }
    }
}

/// 将仪表盘语气映射为高对比度 HUD 颜色。
#[must_use]
pub fn dash_color(tone: DashTone) -> Color32 {
    match tone {
        DashTone::Normal => Color32::WHITE,
        DashTone::Telemetry => Color32::from_rgb(175, 232, 255),
        DashTone::Caution => Color32::from_rgb(255, 214, 112),
        DashTone::Alert => Color32::from_rgb(255, 112, 92),
    }
}

impl Overlay {
    /// 从下往上排，最后一行贴着快捷栏。返回各行占的地方，从下往上。
    pub(super) fn draw_dash(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &super::theme_bridge::HudPalette,
        lines: &[DashLine],
    ) -> Vec<Rect> {
        let screen = super::stage::from_layout(stage.screen());
        let up = lines.iter().rev().zip(NAMES).enumerate();
        up.map(|(i, (line, id))| {
            let y = screen.bottom() - 70. - LINE * i as f32;
            let at = (Pos2::new(screen.center().x, y), Align2::CENTER_BOTTOM);
            let (at, anchor) =
                super::stage::placed(p, stage, id, Layer::Info, at.0, at.1, &line.text, 15.);
            super::hud::label_pal(p, pal, at, anchor, &line.text, 15., dash_color(line.tone))
        })
        .collect()
    }

    /// 渲染四模「暮锻曜仪」矢量平视驾驶舱 HUD（纯 `DrawList` -> `egui::Mesh`），并登记占用矩形。
    pub(super) fn draw_vehicle_hud(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &super::theme_bridge::HudPalette,
        model: &mw_ui::vehicle_hud::VehicleHudModel,
    ) -> Vec<Rect> {
        let screen = super::stage::from_layout(stage.screen());
        let hotbar_top = stage
            .entries()
            .iter()
            .find(|e| e.id == "hotbar")
            .map_or(screen.bottom() - 56.0, |e| e.rect.y);
        let ui_screen =
            mw_ui::draw::Rect::new(screen.min.x, screen.min.y, screen.width(), screen.height());
        let mut list = mw_ui::draw::DrawList::default();
        list.set_look(pal.look);
        let rects = mw_ui::vehicle_hud::draw_vehicle_hud(
            &mut list,
            ui_screen,
            hotbar_top,
            model,
            &mw_ui::measure::FallbackMeasure,
        );
        mw_uipaint::paint(p, &list, 1.0, egui::Vec2::ZERO, &mw_uipaint::FlatIcons);
        let out: Vec<Rect> = rects
            .into_iter()
            .map(|r| Rect::from_min_size(Pos2::new(r.x, r.y), egui::vec2(r.w, r.h)))
            .collect();
        if let Some(chip) = out.last() {
            stage.reserve(
                "vehicle_centers_chip",
                Layer::Info,
                super::stage::to_layout(*chip),
            );
        }
        out
    }

    /// 若当前点击落在驾驶舱右下五大物理中心图例芯片上，则切换 `show_centers`。
    pub(crate) fn toggle_centers_at(
        &mut self,
        pos: (f32, f32),
        screen: (f32, f32),
        hotbar_top: f32,
    ) -> bool {
        let rect = mw_ui::vehicle_hud::center_chip_rect(
            mw_ui::draw::Rect::new(0.0, 0.0, screen.0, screen.1),
            hotbar_top,
        );
        if rect.contains(pos.0, pos.1) {
            self.show_centers = !self.show_centers;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{LayerId, Order};
    use mw_hudlayout::Rect as Cell;

    #[test]
    fn the_lines_stay_above_a_tall_hotbar_and_apart() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(640., 360.));
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let hotbar = Cell::new(140., 270., 360., 80.);
        let mut spots = Vec::new();
        let _ = ctx.run_ui(raw, |root| {
            let p = root
                .ctx()
                .layer_painter(LayerId::new(Order::Foreground, "dash".into()));
            let mut stage = Stage::new(Cell::new(0., 0., 640., 360.), 4.);
            stage.reserve("hotbar", Layer::Hud, hotbar);
            let lines = [
                DashLine::with_tone("失速告警".into(), DashTone::Alert),
                DashLine::with_tone("起飞提示".into(), DashTone::Caution),
                DashLine::with_tone("空速 30".into(), DashTone::Telemetry),
                DashLine::normal("速度 30".into()),
                DashLine::normal("按键".into()),
            ];
            let pal = super::super::theme_bridge::HudPalette::for_look(mw_ui::skin::Look::Dark);
            spots = Overlay::new(None).draw_dash(&p, &mut stage, &pal, &lines);
        });
        assert_eq!(spots.len(), 5);
        assert!(spots[0].bottom() <= hotbar.y);
        for pair in spots.windows(2) {
            assert!(pair[1].bottom() <= pair[0].top());
        }
    }

    #[test]
    fn dash_tones_use_distinct_colors() {
        let colors = [
            dash_color(DashTone::Normal),
            dash_color(DashTone::Telemetry),
            dash_color(DashTone::Caution),
            dash_color(DashTone::Alert),
        ];
        for i in 0..colors.len() {
            for j in (i + 1)..colors.len() {
                assert_ne!(colors[i], colors[j]);
            }
        }
    }
}
