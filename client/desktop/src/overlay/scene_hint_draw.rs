//! 切场景时快捷栏上方那一行按键提示：键帽加动作名。什么时候出现见 `mw_ui::scene_hint`。

use super::stage::{from_layout, to_layout};
use super::theme_bridge::{mono_font, paint_hud_panel, semibold_font, HudPalette};
use super::Overlay;
use egui::{Color32, FontId, Galley, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_hudlayout::{Layer, Shift, Stage};
use mw_keymap::Scene;
use mw_ui::i18n::tr_args;
use mw_ui::scene_hint::{hint_keys, HintKey, SceneHint};
use mw_ui::{InputPromptMode, Settings};
use std::sync::Arc;

const PAD: egui::Vec2 = egui::vec2(8., 5.);
const CAP_PAD: egui::Vec2 = egui::vec2(5., 2.);
/// 键帽和动作名之间、两项之间的空隙。
const INNER: f32 = 5.;
const GAP: f32 = 14.;

/// 提示的状态和这一帧要画的内容。
#[derive(Default)]
pub(crate) struct HintView {
    state: SceneHint,
    keys: Vec<HintKey>,
    alpha: f32,
    /// 请求的界面缩放，绘制时按当帧窗口尺寸计算实际倍率。
    gui_scale: f32,
    /// 开着窗口：贴着屏幕底边、画在界面之上，免得被面板压住。
    over_window: bool,
    /// 窗口两侧收藏栏的右边沿和查询栏的左边沿（点）；提示条只放在两者之间。
    sides: (Option<f32>, Option<f32>),
    /// 上一帧的时刻，秒。
    at: f64,
    /// 按着连锁键时这一下会挖的格数。
    chain: Option<u32>,
}

struct Item {
    key: Arc<Galley>,
    name: Arc<Galley>,
}

impl Item {
    fn cap_width(&self) -> f32 {
        (self.key.size().x + CAP_PAD.x * 2.).max(self.key.size().y + CAP_PAD.y * 2.)
    }

    fn width(&self) -> f32 {
        self.cap_width() + INNER + self.name.size().x
    }
}

impl Overlay {
    /// 每帧调一次。`paused` 时（菜单、聊天、死亡）不出现也不算提示过。
    pub(crate) fn update_scene_hint(
        &mut self,
        scene: &Scene,
        flying: bool,
        paused: bool,
        settings: &Settings,
        prompt: InputPromptMode,
    ) {
        let h = &mut self.hint;
        let dt = (self.now - h.at).clamp(0., 0.25) as f32;
        h.at = self.now;
        let hidden = paused || !self.shown;
        let mode = settings.scene_hints;
        h.state
            .tick(dt, scene, flying, mode, hidden, &settings.keys);
        let alpha = h
            .state
            .alpha(settings.accessibility.reduced_motion)
            .filter(|_| !hidden);
        h.alpha = alpha.unwrap_or(0.);
        h.gui_scale = settings.gui_scale;
        h.over_window = *scene == Scene::Window;
        h.keys = match alpha {
            Some(_) => hint_keys(&settings.keys, &settings.pad_binds, prompt, scene, flying),
            None => Vec::new(),
        };
    }

    /// 记下两侧栏占到哪里，没有的那一侧给 `None`。
    pub(crate) fn set_hint_sides(&mut self, left: Option<f32>, right: Option<f32>) {
        self.hint.sides = (left, right);
    }

    /// 连锁挖掘的格数，准星旁只写一行字，不画虚影。
    pub(crate) fn set_chain_count(&mut self, count: Option<u32>) {
        self.hint.chain = count;
    }

    fn draw_chain_count(&self, p: &Painter, screen: Rect, pal: &HudPalette) {
        let Some(n) = self.hint.chain.filter(|_| self.shown) else {
            return;
        };
        let text = tr_args("hud.chain_count", &[("n", &n.to_string())]);
        let text = p.layout_no_wrap(text, FontId::proportional(13.), pal.text_primary);
        let at = screen.center() + egui::vec2(super::stage::CROSSHAIR_HALF, 4.);
        paint_hud_panel(
            p,
            Rect::from_min_size(at, text.size() + PAD * 2.),
            pal,
            pal.r1,
            None,
        );
        p.galley(at + PAD, text, Color32::WHITE);
    }

    /// 画在快捷栏和各条的上面；放不下的项从后往前省掉。返回占的地方。
    pub(super) fn draw_scene_hint(
        &self,
        p: &Painter,
        stage: &mut Stage,
        pal: &HudPalette,
    ) -> Option<Rect> {
        self.draw_chain_count(p, from_layout(stage.screen()), pal);
        let h = &self.hint;
        if !self.shown || h.alpha <= 0. || h.keys.is_empty() {
            return None;
        }
        let screen = from_layout(stage.screen());
        // 窗口两侧有查询栏和收藏栏，只占中间。
        let share = if h.over_window { 0.6 } else { 1. };
        let glass = pal.look == mw_ui::skin::Look::Glass;
        let mut span = screen.width() * share - 24.;
        if h.over_window {
            let mid = screen.center().x;
            let left = h.sides.0.unwrap_or(screen.left());
            let right = h.sides.1.unwrap_or(screen.right());
            span = span.min(2. * (mid - left).min(right - mid) - 12.);
        }
        let room = if glass || h.over_window {
            span
        } else {
            span.max(160.)
        } - PAD.x * 2.;
        let mut items: Vec<Item> = Vec::new();
        let mut width = 0.;
        for k in &h.keys {
            let item = Item {
                key: p.layout_no_wrap(k.key.clone(), mono_font(12.), pal.text_primary),
                name: p.layout_no_wrap(
                    k.name.clone(),
                    FontId::proportional(12.5),
                    pal.text_secondary,
                ),
            };
            let next = width + item.width() + if items.is_empty() { 0. } else { GAP };
            if next > room {
                break;
            }
            width = next;
            items.push(item);
        }
        let cap_h = items.first()?.key.size().y + CAP_PAD.y * 2.;
        let size = egui::vec2(width, cap_h) + PAD * 2.;
        // 从快捷栏的高度起往上挪，避开生命条和各种提示。
        let hotbar = stage.entries().iter().find(|e| e.id == "hotbar");
        let mut floor = hotbar
            .filter(|_| !h.over_window)
            .map_or(screen.bottom() - 6., |e| from_layout(e.rect).top() - 4.);
        if glass && !h.over_window {
            // HUD 快照中的快捷栏可能还是上一帧的尺寸，按当前窗口重新计算名字上沿。
            let scale = mw_ui::effective_scale(h.gui_scale, (screen.width(), screen.height()));
            let survival = stage.entries().iter().any(|entry| entry.id == "hearts");
            let font_size = mw_ui::hud::HELD_NAME_SIZE * scale;
            let font = semibold_font(p.ctx(), font_size);
            let row = p.fonts_mut(|f| f.row_height(&font));
            // 桌面 HUD 单独画历练条，物品名按无历练条锚定。
            let name_y = mw_ui::hud::held_name_y(screen.height() / scale, survival, false) * scale;
            floor = floor.min(name_y - (row - font_size) / 2.0 - 4.0);
        }
        if glass && floor - size.y < screen.top() {
            return None;
        }
        let want = Rect::from_min_size(
            Pos2::new(screen.center().x - size.x / 2., floor - size.y),
            size,
        );
        // 开着窗口时快捷栏和各条都被盖住了，不用避让。
        let (outer, mut p) = if h.over_window {
            let layer = LayerId::new(Order::Tooltip, "mw-scene-hint".into());
            (want, p.ctx().layer_painter(layer))
        } else if glass {
            let at = stage
                .clone()
                .place("scene_hint", Layer::Info, to_layout(want), Shift::Up);
            // Stage 也会尝试向下，空间不足时可能回到原位。
            if at.bottom() > floor + 0.01
                || stage
                    .entries()
                    .iter()
                    .any(|entry| entry.layer <= Layer::Info && at.overlaps(&entry.rect))
            {
                return None;
            }
            stage.reserve("scene_hint", Layer::Info, at);
            (from_layout(at), p.clone())
        } else {
            let at = stage.place("scene_hint", Layer::Info, to_layout(want), Shift::Up);
            (from_layout(at), p.clone())
        };
        if glass {
            p = p.with_clip_rect(screen);
        }
        p.multiply_opacity(h.alpha);
        paint_hud_panel(&p, outer, pal, pal.r1, None);
        let mut x = outer.left() + PAD.x;
        let y = outer.center().y;
        for item in items {
            let cap = Rect::from_min_size(
                Pos2::new(x, y - cap_h / 2.),
                egui::vec2(item.cap_width(), cap_h),
            );
            p.rect_stroke(
                cap,
                3.,
                Stroke::new(1., pal.text_secondary),
                StrokeKind::Inside,
            );
            let key_at = cap.center() - item.key.size() / 2.;
            p.galley(key_at, item.key.clone(), Color32::WHITE);
            let name_at = Pos2::new(cap.right() + INNER, y - item.name.size().y / 2.);
            p.galley(name_at, item.name.clone(), Color32::WHITE);
            x += item.width() + GAP;
        }
        Some(outer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(o: &Overlay, width: f32) -> (Option<Rect>, Rect) {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 360.));
        let slot = (width / 9.).min(40.);
        let hotbar = Rect::from_min_size(
            Pos2::new(screen.center().x - 4.5 * slot, screen.bottom() - slot - 8.),
            egui::vec2(9. * slot, slot),
        );
        let raw = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut got = None;
        let _ = egui::Context::default().run_ui(raw, |root| {
            let layer = egui::LayerId::new(egui::Order::Foreground, "test".into());
            let p = root.ctx().layer_painter(layer);
            let mut stage = Stage::new(to_layout(screen), 4.);
            stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
            let pal = HudPalette::for_look(mw_ui::skin::Look::Dark);
            got = o.draw_scene_hint(&p, &mut stage, &pal);
        });
        (got, hotbar)
    }

    fn update(o: &mut Overlay, paused: bool) {
        let settings = Settings::default();
        let prompt = InputPromptMode::KeyboardMouse;
        o.update_scene_hint(&Scene::Play, false, paused, &settings, prompt);
    }

    #[test]
    fn stays_on_screen_above_the_hotbar_even_when_narrow() {
        let mut o = Overlay::new(None);
        update(&mut o, false);
        for width in [1280., 640., 360., 240.] {
            let (got, hotbar) = draw(&o, width);
            let got = got.expect("hint drawn");
            assert!(!got.intersects(hotbar), "{width}: {got:?} {hotbar:?}");
            assert!(got.left() >= 0. && got.right() <= width, "{width}: {got:?}");
        }
    }

    #[test]
    fn hidden_hud_and_menus_draw_nothing() {
        let mut o = Overlay::new(None);
        o.shown = false;
        update(&mut o, false);
        assert!(draw(&o, 800.).0.is_none());
        o.shown = true;
        update(&mut o, true);
        assert!(draw(&o, 800.).0.is_none());
        update(&mut o, false);
        assert!(draw(&o, 800.).0.is_some());
    }
}
