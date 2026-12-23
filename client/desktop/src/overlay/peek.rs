//! F3+V、F3+C 换着看渲染的中间画面，F3+O 看重复绘制图。画面由渲染器给，这里只管选和说明。

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, HudPalette};
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2, Rect, Vec2};
use mw_graphics::peek::{Peek, HEAT};
use mw_graphics::Renderer;
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::{tr, tr_args};

/// 选了哪张。换画质后那张可能没有，那时照平常显示并说明。
#[derive(Default)]
pub struct Peeker {
    steps: i32,
    overdraw: bool,
    what: Option<Peek>,
    /// 第几张、共几张；这一档没有选中的那张时为 `None`。
    place: Option<(usize, usize)>,
}

impl Peeker {
    /// 往后或往前换一张，走到头就关掉。
    pub fn step(&mut self, by: i32) {
        self.steps += by;
    }

    /// 开关重复绘制图；正在看别的就换过去。
    pub fn overdraw(&mut self) {
        self.overdraw = !self.overdraw;
    }

    /// 每次画之前调用。没在看也没按键时只确认渲染器也关着。
    pub fn apply(&mut self, gpu: &mut Renderer) {
        let steps = std::mem::take(&mut self.steps);
        let overdraw = std::mem::take(&mut self.overdraw);
        if steps == 0 && !overdraw && self.what.is_none() {
            gpu.set_peek(None);
            return;
        }
        let all = gpu.peeks();
        if overdraw {
            self.what = Some(Peek::Overdraw).filter(|w| self.what != Some(*w));
        }
        self.what = moved(&all, self.what, steps);
        let at = |w| all.iter().position(|x| *x == w);
        self.place = self.what.and_then(at).map(|k| (k + 1, all.len()));
        gpu.set_peek(self.what);
    }
}

/// 从 `now` 走 `steps` 张。平常画面算一圈里的第 0 张。
fn moved(all: &[Peek], now: Option<Peek>, steps: i32) -> Option<Peek> {
    if steps == 0 {
        return now;
    }
    let at = now.and_then(|w| all.iter().position(|x| *x == w));
    let k = at.map_or(0, |k| k as i32 + 1) + steps;
    let k = k.rem_euclid(all.len() as i32 + 1);
    (k > 0).then(|| all[k as usize - 1])
}

/// 名字和怎么看。
fn text(what: Peek) -> String {
    tr(match what {
        Peek::Overdraw => "desk.peek.overdraw",
        Peek::ShadowNear => "desk.peek.shadow_near",
        Peek::ShadowFar => "desk.peek.shadow_far",
        Peek::Clouds => "desk.peek.clouds",
        Peek::Mirror => "desk.peek.mirror",
        Peek::Albedo => "desk.peek.albedo",
        Peek::Normal => "desk.peek.normal",
        Peek::Occlusion => "desk.peek.occlusion",
        Peek::SkyLight => "desk.peek.sky_light",
        Peek::BlockLight => "desk.peek.block_light",
        Peek::Glow => "desk.peek.glow",
        Peek::Roughness => "desk.peek.roughness",
        Peek::Metal => "desk.peek.metal",
        Peek::Wetness => "desk.peek.wetness",
        Peek::Indirect => "desk.peek.indirect",
        Peek::Depth => "desk.peek.depth",
        Peek::Scene => "desk.peek.scene",
        Peek::Motion => "desk.peek.motion",
        Peek::Reactive => "desk.peek.reactive",
        Peek::Upscaled => "desk.peek.upscaled",
    })
}

impl Overlay {
    /// 屏幕上方的说明；经 `Stage` 避让 `look_card` 与精英血条；重复绘制图另画色阶条。
    pub(super) fn draw_peek(&self, p: &Painter, stage: &mut Stage, pal: &HudPalette) {
        let Some(what) = self.peek.what else { return };
        let head = match self.peek.place {
            Some((k, n)) => {
                let (k, n) = (k.to_string(), n.to_string());
                let args = [("what", text(what)), ("k", k), ("n", n)];
                tr_args(
                    "desk.peek.head",
                    &args.each_ref().map(|(a, b)| (*a, b.as_str())),
                )
            }
            None => tr("desk.peek.absent"),
        };
        let keys = tr("desk.peek.keys");
        let gh = p.layout_no_wrap(head, mono_font(12.5), pal.process);
        let gk = p.layout_no_wrap(keys, egui::FontId::proportional(11.5), pal.text_secondary);
        let heat_row = what == Peek::Overdraw && self.peek.place.is_some();
        let cell = Vec2::new(34., 18.);
        let content_w = gh.size().x.max(gk.size().x).max(if heat_row {
            cell.x * HEAT.len() as f32
        } else {
            0.0
        });
        let pad = 8.0;
        let w = content_w + pad * 2.0;
        let h =
            pad * 2.0 + gh.size().y + 3.0 + gk.size().y + if heat_row { cell.y + 6.0 } else { 0.0 };
        let screen = from_layout(stage.screen());
        let want = Rect::from_min_size(
            Pos2::new(((screen.width() - w) * 0.5).floor(), 12.0),
            Vec2::new(w, h),
        );
        let card = from_layout(stage.place("peek", Layer::Info, to_layout(want), Shift::Down));
        paint_hud_panel(p, card, pal, pal.r1, Some(pal.process));
        let mut y = card.top() + pad;
        let gh_h = gh.size().y;
        p.galley(
            Pos2::new(card.center().x - gh.size().x * 0.5, y),
            gh,
            pal.process,
        );
        y += gh_h + 3.0;
        let gk_h = gk.size().y;
        p.galley(
            Pos2::new(card.center().x - gk.size().x * 0.5, y),
            gk,
            pal.text_secondary,
        );
        if !heat_row {
            return;
        }
        y += gk_h + 6.0;
        let mut x = card.center().x - cell.x * HEAT.len() as f32 * 0.5;
        for (k, [r, g, b]) in HEAT.into_iter().enumerate() {
            let box_r = Rect::from_min_size(Pos2::new(x, y), cell);
            p.rect_filled(box_r, 0.0, Color32::from_rgb(r, g, b));
            let more = if k + 1 == HEAT.len() { "+" } else { "" };
            p.text(
                box_r.center(),
                Align2::CENTER_CENTER,
                format!("{k}{more}"),
                mono_font(11.0),
                Color32::WHITE,
            );
            x += cell.x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_goes_round_through_the_ordinary_picture() {
        let all = [Peek::Overdraw, Peek::Depth, Peek::Scene];
        let mut now = None;
        let mut seen = vec![];
        for _ in 0..4 {
            now = moved(&all, now, 1);
            seen.push(now);
        }
        assert_eq!(seen, [Some(all[0]), Some(all[1]), Some(all[2]), None]);
        assert_eq!(moved(&all, None, -1), Some(Peek::Scene));
        assert_eq!(moved(&all, Some(Peek::Depth), 0), Some(Peek::Depth));
        // 换画质后没有这张了，从头数起。
        assert_eq!(moved(&all, Some(Peek::Motion), 1), Some(Peek::Overdraw));
    }
}
