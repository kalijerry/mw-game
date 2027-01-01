//! 新建世界页的世界选项配置弹窗（模式、难度、极限、奖励箱、预设及超平坦层厚）。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::title::world_options::{
    CreateModeChoice, DifficultyChoice, WorldOptionsSelection, WorldPresetChoice, BIOME_SLUGS,
};
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;

const STEP_W: f32 = 26.0;

impl super::create::CreatePage {
    pub(super) fn rules_button(&self) -> Rect {
        let p = self.panel_rect();
        let (create, _) = self.buttons();
        let x = p.x + PAD;
        let avail = (create.x - x - 8.0).max(0.0);
        let w = if avail >= 216.0 {
            ((avail - 8.0) * 0.5).floor().min(124.0)
        } else {
            avail.min(124.0)
        };
        Rect::new(x, create.y, w, 30.0)
    }

    pub(super) fn options_button(&self) -> Rect {
        let (create, _) = self.buttons();
        let x = self.rules_button().right() + 8.0;
        Rect::new(x, create.y, (create.x - x - 8.0).clamp(0.0, 124.0), 30.0)
    }
}

#[derive(Default)]
pub(super) struct OptionsModal {
    pub(super) open: bool,
    pub(super) landscapes: Vec<super::LandscapeChoice>,
    pub(super) landscape_page: usize,
}

impl OptionsModal {
    pub(super) fn reset(&mut self) {
        self.open = false;
        self.landscape_page = 0;
    }

    pub(super) fn panel_rect(&self, size: (f32, f32)) -> Rect {
        let max_w = size.0.max(220.0);
        let max_h = size.1.max(240.0);
        let w = (size.0 - 24.0).clamp(280.0, 560.0).min(max_w);
        let h = (size.1 - 24.0).clamp(260.0, 440.0).min(max_h);
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn show_hardcore_note(&self, opts: &WorldOptionsSelection, panel: Rect) -> bool {
        opts.hardcore && (!self.has_landscapes(opts) || panel.h >= 380.0)
    }

    pub(super) fn mode_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        Rect::new(p.x + PAD, p.y + 52.0, (p.w - 2.0 * PAD).max(160.0), 26.0)
    }

    pub(super) fn diff_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        Rect::new(p.x + PAD, p.y + 100.0, (p.w - 2.0 * PAD).max(160.0), 26.0)
    }

    pub(super) fn hardcore_row(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        let w = ((p.w - 2.0 * PAD - 8.0) * 0.5).floor();
        Rect::new(p.x + PAD, p.y + 136.0, w, 30.0)
    }

    pub(super) fn bonus_row(&self, size: (f32, f32)) -> Rect {
        let r = self.hardcore_row(size);
        Rect::new(r.right() + 8.0, r.y, r.w, r.h)
    }

    pub(super) fn preset_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        Rect::new(p.x + PAD, p.y + 190.0, (p.w - 2.0 * PAD).max(160.0), 26.0)
    }

    pub(super) fn flat_layer_btns(&self, size: (f32, f32), idx: usize) -> (Rect, Rect, Rect) {
        let p = self.panel_rect(size);
        let col = (idx % 2) as f32;
        let row = (idx / 2) as f32;
        let gap = 8.0;
        let bw = ((p.w - 2.0 * PAD - gap) * 0.5).floor();
        let rect = Rect::new(
            p.x + PAD + col * (bw + gap),
            p.y + 244.0 + row * 32.0,
            bw,
            26.0,
        );
        let minus = Rect::new(
            rect.right() - 2.0 * STEP_W - 38.0,
            rect.y + 2.0,
            STEP_W,
            22.0,
        );
        let plus = Rect::new(rect.right() - STEP_W - 4.0, rect.y + 2.0, STEP_W, 22.0);
        (rect, minus, plus)
    }

    pub(super) fn biome_btns(&self, size: (f32, f32)) -> (Rect, Rect, Rect) {
        let p = self.panel_rect(size);
        let rect = Rect::new(p.x + PAD, p.y + 246.0, (p.w - 2.0 * PAD).max(160.0), 30.0);
        let prev = Rect::new(
            rect.right() - 2.0 * STEP_W - 8.0,
            rect.y + 4.0,
            STEP_W,
            22.0,
        );
        let next = Rect::new(rect.right() - STEP_W - 4.0, rect.y + 4.0, STEP_W, 22.0);
        (rect, prev, next)
    }

    pub(super) fn footer_btns(&self, size: (f32, f32)) -> (Rect, Rect) {
        let p = self.panel_rect(size);
        let y = p.bottom() - PAD - 30.0;
        let done = Rect::new(p.right() - PAD - 92.0, y, 92.0, 30.0);
        let reset = Rect::new(p.x + PAD, y, 108.0, 30.0);
        (reset, done)
    }

    pub(super) fn reload_button(&self, size: (f32, f32)) -> Option<Rect> {
        let (reset, done) = self.footer_btns(size);
        let width = (done.x - reset.right() - 16.0).min(140.0);
        (width >= 72.0).then(|| Rect::new(reset.right() + 8.0, reset.y, width, reset.h))
    }

    pub(super) fn event(
        &mut self,
        size: (f32, f32),
        pointer: (f32, f32),
        opts: &mut WorldOptionsSelection,
        ev: &UiEvent,
        sounds: &mut Vec<UiSound>,
    ) {
        match *ev {
            UiEvent::Key(key @ (Key::Left | Key::Right)) => {
                self.step_preset(key == Key::Right, opts, sounds);
            }
            UiEvent::Key(Key::Escape | Key::Enter) => {
                self.open = false;
                sounds.push(UiSound::Back);
            }
            UiEvent::Press {
                button: Button::Left,
                shift,
            } => {
                let (x, y) = pointer;
                let (reset, done) = self.footer_btns(size);
                if done.contains(x, y) {
                    self.open = false;
                    sounds.push(UiSound::Click);
                    return;
                }
                if reset.contains(x, y) {
                    *opts = WorldOptionsSelection::default();
                    self.landscape_page = 0;
                    sounds.push(UiSound::Tab);
                    return;
                }
                let mode_r = self.mode_rect(size);
                if mode_r.contains(x, y) {
                    if opts.hardcore {
                        sounds.push(UiSound::Denied);
                    } else if let Some(idx) = segment_rects(mode_r, 4)
                        .iter()
                        .position(|r| x >= r.x && x < r.right())
                    {
                        opts.set_mode(CreateModeChoice::ALL[idx]);
                        sounds.push(UiSound::Tab);
                    }
                    return;
                }
                let diff_r = self.diff_rect(size);
                if diff_r.contains(x, y) {
                    if opts.hardcore {
                        sounds.push(UiSound::Denied);
                    } else if let Some(idx) = segment_rects(diff_r, 4)
                        .iter()
                        .position(|r| x >= r.x && x < r.right())
                    {
                        opts.set_difficulty(DifficultyChoice::ALL[idx]);
                        sounds.push(UiSound::Tab);
                    }
                    return;
                }
                if self.hardcore_row(size).contains(x, y) {
                    opts.set_hardcore(!opts.hardcore);
                    sounds.push(UiSound::Toggle(opts.hardcore));
                    return;
                }
                if self.bonus_row(size).contains(x, y) {
                    opts.bonus_chest = !opts.bonus_chest;
                    sounds.push(UiSound::Toggle(opts.bonus_chest));
                    return;
                }
                let preset_r = self.preset_rect(size);
                if preset_r.contains(x, y) {
                    let count =
                        WorldPresetChoice::ALL.len() + usize::from(self.has_landscapes(opts));
                    if let Some(idx) = segment_rects(preset_r, count)
                        .iter()
                        .position(|r| x >= r.x && x < r.right())
                    {
                        if let Some(&preset) = WorldPresetChoice::ALL.get(idx) {
                            opts.landscape = None;
                            opts.preset = preset;
                            sounds.push(UiSound::Tab);
                        } else if opts.landscape.is_some() {
                            return;
                        } else if let Some(i) = self.landscapes.iter().position(|l| l.available) {
                            self.pick_landscape(i, opts, sounds);
                        } else {
                            sounds.push(UiSound::Denied);
                        }
                    }
                    return;
                }
                if self.landscape_click(size, pointer, opts, sounds) {
                    return;
                }
                if opts.preset == WorldPresetChoice::Flat {
                    let step = if shift { 10 } else { 1 };
                    for idx in 0..4 {
                        let (_, minus, plus) = self.flat_layer_btns(size, idx);
                        if minus.contains(x, y) {
                            opts.flat_layers.adjust(idx, -step);
                            sounds.push(UiSound::Click);
                            return;
                        }
                        if plus.contains(x, y) {
                            opts.flat_layers.adjust(idx, step);
                            sounds.push(UiSound::Click);
                            return;
                        }
                    }
                } else if opts.preset == WorldPresetChoice::SingleBiome {
                    let (_, prev, next) = self.biome_btns(size);
                    let len = BIOME_SLUGS.len();
                    if prev.contains(x, y) {
                        opts.single_biome_idx = (opts.single_biome_idx + len - 1) % len;
                        sounds.push(UiSound::Click);
                    } else if next.contains(x, y) {
                        opts.single_biome_idx = (opts.single_biome_idx + 1) % len;
                        sounds.push(UiSound::Click);
                    }
                }
            }
            _ => {}
        }
    }
}
