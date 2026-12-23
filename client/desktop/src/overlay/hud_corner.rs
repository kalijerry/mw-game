//! 右上角的小地图、坐标、时钟与联机标记，以及目标文字。开着窗口时整块不画。

use egui::{Align2, Color32, Painter, Pos2};
use mw_hudlayout::{Layer, Stage};
use mw_ui::i18n::{tr, tr_args};

use super::hud::{label, HudInfo};
use super::Overlay;

impl Overlay {
    pub(super) fn draw_corner(
        &self,
        ctx: &egui::Context,
        p: &Painter,
        info: &HudInfo,
        stage: &mut Stage,
    ) {
        let screen = ctx.content_rect();
        let mut y = 12.;
        if self.minimap {
            y = self.draw_minimap(ctx, p, info, stage);
            let right = Pos2::new(screen.right() - 12., y);
            let (v, name) = (info.pos, info.biome);
            let at = format!("{:.0}  {:.0}  {:.0}\n{name}", v.x, v.y, v.z);
            let r = label(p, right, Align2::RIGHT_TOP, &at, 15., Color32::WHITE);
            stage.reserve("coords", Layer::Hud, super::stage::to_layout(r));
            y = r.bottom() + 6.;
        }
        let phase = if self.clock.is_day() {
            "desk.hud.day"
        } else {
            "desk.hud.night"
        };
        let clock = format!("{} {}", self.clock.text(), tr(phase));
        let clock = if self.clock.frozen() {
            tr_args("desk.hud.clock_frozen", &[("clock", &clock)])
        } else {
            clock
        };
        let r = label(
            p,
            Pos2::new(screen.right() - 12., y),
            Align2::RIGHT_TOP,
            &clock,
            14.,
            Color32::from_gray(225),
        );
        stage.reserve("clock", Layer::Hud, super::stage::to_layout(r));
        self.draw_net_badge(p, screen, r.bottom() + 6.);
        self.draw_goal(p, info);
    }
}
