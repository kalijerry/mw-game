//! 小地图旁的信息栏：坐标、群系、光照、时间、镜头角度，每行能单独开关（默认只有坐标）。

use super::hud::{facing, HudInfo};
use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_skin, HudPalette};
use super::Overlay;
use egui::{Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Stage};
use mw_play::VoxelGame;
use mw_ui::i18n::tr_args;
use mw_ui::settings::MapInfo;

/// 信息栏的状态。
#[derive(Default)]
pub(crate) struct InfoBar {
    show: MapInfo,
    /// 脚下的光照（方块，天空）；区块还没载入时为空。
    light: Option<(u8, u8)>,
    /// 按过设置键，窗口循环去开设置页。
    pub wants_settings: bool,
}

impl InfoBar {
    /// 每帧读一次脚下的光照。
    pub(super) fn read(&mut self, game: &VoxelGame) {
        let cell = mw_player::cell_at(game.player().body.pos);
        self.light = game.light_at(cell).map(|l| (l.block, l.sky));
    }
}

const PAD: egui::Vec2 = egui::vec2(8., 4.);
const GAP: f32 = 2.;

/// 默认贴在地图下方，靠底时翻到上方。矮屏幕上两边都放不下时改用较宽的一侧。
fn info_rect(screen: Rect, map: Rect, size: egui::Vec2) -> Rect {
    let bounds = screen.shrink(4.);
    let left = map.center().x - size.x / 2.;
    let below = map.bottom() + 8.;
    let above = map.top() - 8. - size.y;
    let mut pos = if below + size.y <= bounds.bottom() {
        Pos2::new(left, below)
    } else if above >= bounds.top() {
        Pos2::new(left, above)
    } else {
        let x = if map.center().x > bounds.center().x {
            map.left() - 8. - size.x
        } else {
            map.right() + 8.
        };
        Pos2::new(x, map.center().y - size.y / 2.)
    };
    pos.x = pos.x.min(bounds.right() - size.x).max(bounds.left());
    pos.y = pos.y.min(bounds.bottom() - size.y).max(bounds.top());
    Rect::from_min_size(pos, size)
}

/// 一天里的小时数（0 至 24）写成时间。
fn clock_text(fraction: f32, hour12: bool) -> String {
    let total = (fraction * 24. * 60.) as u32 % (24 * 60);
    let (h, m) = (total / 60, total % 60);
    if !hour12 {
        return format!("{h:02}:{m:02}");
    }
    let key = if h < 12 { "desk.hud.am" } else { "desk.hud.pm" };
    let h = (h + 11) % 12 + 1;
    tr_args(key, &[("time", &format!("{h}:{m:02}"))])
}

impl Overlay {
    /// 把设置里和地图有关的项交给叠加层。
    pub(crate) fn apply_settings(&mut self, s: &mw_ui::Settings) {
        self.dots.show = s.map_marks;
        self.info.show = s.map_info;
        self.lights.show = s.light_grid;
        self.privacy = s.privacy_mode;
        self.keep_death_history = s.keep_death_history;
        self.render_distance_chunks = s.render_distance;
    }

    /// 信息栏现在要写的几行。
    pub(super) fn info_lines(&self, info: &HudInfo, show: MapInfo) -> Vec<String> {
        let mut lines = Vec::new();
        if show.coords {
            let at = [info.pos.x, info.pos.y, info.pos.z].map(|v| v.floor() as i64);
            lines.push(mw_ui::privacy::mask_xyz_comma(
                self.privacy,
                at[0],
                at[1],
                at[2],
            ));
        }
        if show.biome && !info.biome.is_empty() {
            lines.push(info.biome.to_owned());
        }
        if let Some((block, sky)) = self.info.light.filter(|_| show.light) {
            let args = [("block", &*block.to_string()), ("sky", &*sky.to_string())];
            lines.push(tr_args("desk.hud.light", &args));
        }
        if show.time {
            let time = clock_text(self.clock.fraction(), show.hour12);
            lines.push(if self.clock.frozen() {
                tr_args("desk.hud.clock_frozen", &[("clock", &time)])
            } else {
                time
            });
        }
        if show.angle {
            let yaw = info.yaw.to_degrees().rem_euclid(360.);
            let args = [
                ("dir", &*facing(info.yaw)),
                ("yaw", &*format!("{yaw:.0}")),
                ("pitch", &*format!("{:.0}", info.pitch.to_degrees())),
            ];
            lines.push(tr_args("desk.hud.angle", &args));
        }
        lines
    }

    /// 按实际行高摆放信息栏，返回地图与信息栏共同占用的底边。
    pub(super) fn draw_map_info(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
        info: &HudInfo,
        map: Rect,
    ) -> f32 {
        let lines: Vec<_> = self
            .info_lines(info, self.info.show)
            .into_iter()
            .map(|t| p.layout_no_wrap(t, mono_font(12.), pal.text_primary))
            .collect();
        if lines.is_empty() {
            return map.bottom() + 4.;
        }
        let w = lines.iter().map(|g| g.size().x).fold(0., f32::max);
        let h: f32 = lines.iter().map(|g| g.size().y + GAP).sum::<f32>() - GAP;
        let size = egui::vec2(w, h) + PAD * 2.;
        let outer = info_rect(from_layout(stage.screen()), map, size);
        paint_hud_skin(
            p,
            outer,
            pal,
            info.skin.as_deref(),
            "panel_hud",
            pal.r1,
            None,
        );
        let mut cy = outer.top() + PAD.y;
        for g in lines {
            let at = Pos2::new(outer.center().x - g.size().x / 2., cy);
            cy += g.size().y + GAP;
            p.galley(at, g, pal.text_primary);
        }
        stage.reserve("coords", Layer::Hud, to_layout(outer));
        outer.bottom().max(map.bottom() + 4.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(ctx: &egui::Context, o: &Overlay, size: egui::Vec2) -> Stage {
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut stage = Stage::new(to_layout(screen), 4.);
        let info = super::super::tests_stage::empty_info(mw_ui::skin::Look::Dark);
        let pal = HudPalette::for_look(info.look);
        let _ = ctx.run_ui(raw, |root| {
            let p = root.ctx().layer_painter(egui::LayerId::background());
            o.draw_minimap(root.ctx(), &p, &pal, &info, &mut stage);
        });
        stage
    }

    fn visible_pair(stage: &Stage) -> (Rect, Rect) {
        let get = |id: &str| {
            let entry = stage.entries().iter().find(|e| e.id == id).unwrap();
            assert!(entry.rect.inside(&stage.screen()), "{id} 越界 {entry:?}");
            from_layout(entry.rect)
        };
        let map = get("minimap");
        let bar = get("coords");
        assert!(!map.intersects(bar), "{map:?} 与 {bar:?} 重叠");
        (map, bar)
    }

    #[test]
    fn minimap_info_follows_all_corners_and_window_shrinks() {
        let ctx = egui::Context::default();
        let mut o = Overlay::new(None);
        o.info.light = Some((4, 12));
        let desktop = egui::vec2(1280., 800.);
        let compact = egui::vec2(640., 360.);
        let (map, bar) = visible_pair(&draw(&ctx, &o, desktop));
        assert!(bar.top() > map.bottom());
        let single_line = bar.height();
        for all in [false, true] {
            o.info.show = MapInfo {
                biome: all,
                light: all,
                time: all,
                angle: all,
                ..Default::default()
            };
            for offset in [[0, 0], [1280, 0], [0, 800], [1280, 800]] {
                o.mini.opts.offset = offset;
                for size in [desktop, compact] {
                    let (map, bar) = visible_pair(&draw(&ctx, &o, size));
                    assert_eq!(bar.height() > single_line * 2., all);
                    if offset[1] == 0 {
                        assert!(bar.top() > map.bottom());
                    } else {
                        assert!(bar.bottom() < map.top());
                    }
                    assert_eq!(o.mini.opts.offset, offset);
                }
            }
        }
        // 大号小地图在矮屏垂直居中时，上下均放不下五行信息。
        o.mini.opts.size = 3;
        o.mini.opts.offset = [12, 82];
        let short = egui::vec2(640., 300.);
        let (map, bar) = visible_pair(&draw(&ctx, &o, short));
        assert!(bar.right() < map.left());
        o.mini.opts.offset = [640, 82];
        let (map, bar) = visible_pair(&draw(&ctx, &o, short));
        assert!(bar.left() > map.right());
    }

    #[test]
    fn enlarged_map_and_disabled_info_do_not_reserve_a_bar() {
        let ctx = egui::Context::default();
        let mut o = Overlay::new(None);
        let size = egui::vec2(960., 600.);
        o.mini.enlarged = true;
        assert!(draw(&ctx, &o, size).entries().is_empty());
        o.mini.enlarged = false;
        o.info.show.coords = false;
        let stage = draw(&ctx, &o, size);
        assert_eq!(stage.entries().len(), 1);
        assert_eq!(stage.entries()[0].id, "minimap");
    }

    #[test]
    fn clock_reads_in_both_styles() {
        assert_eq!(clock_text(0.3, false), "07:12");
        assert!(clock_text(0.3, true).contains("7:12"));
        assert!(clock_text(0.75, true).contains("6:00"));
        assert!(clock_text(0., true).contains("12:00"));
        assert_ne!(clock_text(0., true), clock_text(0.5, true));
    }

    #[test]
    fn only_coordinates_show_by_default() {
        let o = Overlay::new(None);
        let info = super::super::tests_minimap::info_at(glam::DVec3::new(1.5, 70., -2.5));
        assert_eq!(o.info_lines(&info, MapInfo::default()), ["1, 70, -3"]);
        let all = MapInfo {
            biome: true,
            light: true,
            time: true,
            angle: true,
            ..Default::default()
        };
        // 光照还没读到时不写这一行。
        assert_eq!(
            o.info_lines(&info, all).len(),
            3 + usize::from(!info.biome.is_empty())
        );
    }
}
