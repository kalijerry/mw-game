//! 在构建渲染器、等区块的空闲帧里分批写入局内常用字形。进场不等队列清空。

use crate::gameui::GameUi;
use crate::overlay::theme_bridge::{mono_font, semibold_font};
use crate::overlay::Overlay;
use egui::{Color32, Context, FontId};
use mw_ui::i18n::tr;
use mw_ui::tokens::{FONT_CAPTION, FONT_MICRO};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct HudGlyphs(VecDeque<(FontId, char)>);

impl HudGlyphs {
    pub(crate) fn new(
        ctx: &Context,
        overlay: &Overlay,
        ui: &GameUi,
        pure_base: bool,
        scale: f32,
    ) -> Self {
        let mut queue = VecDeque::new();
        let mut add = |font: FontId, text: &str| {
            // 自定义文案可能很长，预排只看开头，其余照常按需画。
            queue.extend(text.chars().take(96).map(|ch| (font.clone(), ch)));
        };
        let creative = ui.mode() == crate::survival::Mode::Creative;
        if !pure_base {
            if let Some((title, body)) = overlay.goal_text(creative) {
                add(semibold_font(ctx, 14.5), &title);
                add(FontId::proportional(13.5), &body);
            }
        }
        for key in [
            "desk.map.north",
            "desk.map.east",
            "desk.map.south",
            "desk.map.west",
        ] {
            add(semibold_font(ctx, 13.), &tr(key));
        }
        let mode = if creative {
            "desk.hud.mode_creative"
        } else {
            "desk.hud.mode_survival"
        };
        add(semibold_font(ctx, 12.), &tr(mode));
        if ui.ui.settings.map_info.coords {
            add(mono_font(12.), "-0123456789, ");
        }
        add(mono_font(FONT_MICRO.min(9.) * scale), "123456789");
        add(mono_font((FONT_CAPTION + 1.) * scale), "0123456789");
        Self(queue)
    }

    /// 每次只给一毫秒，至少做完一个字。只写字库，不画局内画面、不消费输入。
    pub(crate) fn step(&mut self, ctx: &Context) {
        if !self.pending() {
            return;
        }
        crate::probe::timed("load.ui.glyphs", || {
            let start = Instant::now();
            ctx.fonts_mut(|fonts| {
                while let Some((font, ch)) = self.0.pop_front() {
                    let _ = fonts.layout_no_wrap(ch.to_string(), font, Color32::WHITE);
                    if start.elapsed() >= Duration::from_millis(1) {
                        break;
                    }
                }
            });
        });
    }

    pub(crate) fn pending(&self) -> bool {
        !self.0.is_empty()
    }
}

#[test]
fn loading_glyphs_never_advances_the_goal_or_draws_the_hud() {
    let ctx = Context::default();
    let _ = ctx.run_ui(Default::default(), |_| {});
    let overlay = Overlay::new(None);
    let mut ui = GameUi::new(Default::default()).unwrap();
    ui.set_mode(crate::survival::Mode::Survival);
    let goal = overlay.goal_text(false).unwrap();
    let mut active = HudGlyphs::new(&ctx, &overlay, &ui, false, 1.);
    let base = HudGlyphs::new(&ctx, &overlay, &ui, true, 1.);
    assert!(active.0.len() > base.0.len());
    while active.pending() {
        let before = active.0.len();
        active.step(&ctx);
        assert!(active.0.len() < before);
    }
    active.step(&ctx);
    assert_eq!(overlay.goal_text(false), Some(goal));
    assert!(overlay.goal_text(true).is_none());
    assert!(ui.take_actions().is_empty());
    let frame = ctx.run_ui(Default::default(), |_| {});
    assert!(frame.shapes.is_empty());
}
