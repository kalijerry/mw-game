//! 按住查看独立的小世界。工厂特性的场景依赖只在这里使用，界面从运行器读取快照。

use super::{Key, Play};
use mw_demo_scene::{SceneError, SceneRunner, SceneSnapshot};
use std::time::{Duration, Instant};
use winit::{
    event::{ElementState, MouseButton, WindowEvent},
    keyboard::PhysicalKey,
};

mod draw;
mod sample;

const PLAYBACK_STEP: Duration = Duration::from_millis(1250);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trigger {
    Key(Key),
    Mouse(MouseButton),
}

pub(super) struct Preview {
    trigger: Trigger,
    modifiers: (bool, bool, bool),
    runner: SceneRunner,
    snapshot: SceneSnapshot,
    next_step: Instant,
    playing: bool,
    error: bool,
    orbit: glam::Vec2,
    binding_label: String,
}

impl Preview {
    fn new(trigger: Trigger, binding: &str) -> Result<Self, SceneError> {
        let (ctrl, alt, shift, _) = mw_keymap::split_chord(binding);
        let runner = sample::crusher()?;
        let snapshot = runner.snapshot();
        Ok(Self {
            trigger,
            modifiers: (ctrl, alt, shift),
            runner,
            snapshot,
            next_step: Instant::now() + PLAYBACK_STEP,
            playing: true,
            error: false,
            orbit: glam::Vec2::ZERO,
            binding_label: mw_ui::keybinds::key_label(binding),
        })
    }

    fn step(&mut self, forward: bool) {
        let result = if forward {
            self.runner.step_forward()
        } else {
            self.runner.step_back()
        };
        match result {
            Ok(true) => self.snapshot = self.runner.snapshot(),
            Ok(false) => self.playing = false,
            Err(_) => {
                self.error = true;
                self.playing = false;
            }
        }
        if self.snapshot.step_index == self.snapshot.total_steps {
            self.playing = false;
        }
    }

    fn key(&mut self, key: Key) {
        if self.error {
            return;
        }
        match key {
            Key::Space if self.snapshot.step_index < self.snapshot.total_steps => {
                self.playing = !self.playing;
                self.next_step = Instant::now() + PLAYBACK_STEP;
            }
            Key::ArrowLeft | Key::ArrowRight => {
                self.playing = false;
                self.step(key == Key::ArrowRight);
            }
            _ => {}
        }
    }
}

impl Play {
    /// 把已消费的窗口事件留在独立预览中，避免它们又进入物品界面。
    pub(super) fn demo_window_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput { event, .. } => match event.physical_key {
                PhysicalKey::Code(key) => self.demo_key(
                    key,
                    event.text.as_deref(),
                    event.repeat,
                    event.state == ElementState::Pressed,
                ),
                _ => self.demo.is_some(),
            },
            WindowEvent::MouseInput { button, state, .. } => {
                self.demo_mouse(*button, *state == ElementState::Pressed)
            }
            WindowEvent::Touch(_) | WindowEvent::MouseWheel { .. } => self.demo.is_some(),
            _ => false,
        }
    }

    pub(super) fn demo_key(
        &mut self,
        raw: Key,
        text: Option<&str>,
        repeat: bool,
        down: bool,
    ) -> bool {
        if self.demo_key_up == Some(raw) {
            if !down {
                self.demo_key_up = None;
            }
            return true;
        }
        if let Some(preview) = &mut self.demo {
            self.input.track(raw, down);
            if down {
                if !repeat && preview.trigger != Trigger::Key(raw) {
                    preview.key(raw);
                }
            } else {
                let released = match preview.trigger {
                    Trigger::Key(main) => {
                        let held = self.input.chord(main);
                        let (ctrl, alt, shift, _) = mw_keymap::split_chord(&held);
                        let (needs_ctrl, needs_alt, needs_shift) = preview.modifiers;
                        raw == main
                            || (needs_ctrl && !ctrl)
                            || (needs_alt && !alt)
                            || (needs_shift && !shift)
                    }
                    Trigger::Mouse(_) => false,
                };
                if released {
                    if let Trigger::Key(main) = preview.trigger {
                        if raw != main {
                            self.demo_key_up = Some(main);
                        }
                    }
                    self.demo = None;
                }
                if let Some(key) = self.input.held_event(raw, false, false) {
                    self.press_key(key, None, false, false);
                }
            }
            return true;
        }
        if !down || repeat {
            return false;
        }
        // 配方页默认接收搜索文字，保留文字键与正在组字的输入。
        if self.vui.ui.typing() && text.is_some_and(|s| s.chars().any(|c| !c.is_control())) {
            return false;
        }
        let chord = self.input.chord(raw);
        self.try_demo(Trigger::Key(raw), &chord)
    }

    pub(super) fn demo_mouse(&mut self, button: MouseButton, down: bool) -> bool {
        let trigger = Trigger::Mouse(button);
        if let Some(preview) = &self.demo {
            if !down && preview.trigger == trigger {
                self.demo = None;
            }
            return true;
        }
        down && self.try_demo(trigger, &super::binds::mouse_name(button))
    }

    fn try_demo(&mut self, trigger: Trigger, chord: &str) -> bool {
        if self.preedit
            || self.command.active()
            || self.overlay.captures()
            || self.left_down
            || self.vui.ui.ui.flow_open()
            || self.vui.ui.ui.preset_dialog_open()
        {
            return false;
        }
        let keymap = self.vui.ui.ui.settings.keys.keymap();
        let binding = keymap.binding(crate::extensions::DEMO_SCENE);
        let plain = mw_keymap::split_chord(chord).3;
        if binding.is_empty() || (binding != chord && binding != plain) {
            return false;
        }
        let (scene, flying) = self.key_scene();
        let action = keymap
            .resolve(chord, &scene, flying)
            .or_else(|| keymap.resolve(plain, &scene, flying));
        if !action.is_some_and(|a| a.id == crate::extensions::DEMO_SCENE)
            || self.gui.egui_ctx().input(|i| i.pointer.any_down())
            || !self.demo_target()
        {
            return false;
        }
        match Preview::new(trigger, binding) {
            Ok(preview) => {
                self.demo = Some(Box::new(preview));
                self.clear_held_actions();
                self.mouse = glam::Vec2::ZERO;
            }
            Err(err) => self.push_notice(err.to_string()),
        }
        true
    }

    fn demo_target(&self) -> bool {
        match self.vui.ui.ui.screen {
            mw_ui::Screen::Hud if self.locked => self
                .looked_at
                .as_ref()
                .is_some_and(|look| look.block() == sample::CRUSHER),
            mw_ui::Screen::Inventory(_) | mw_ui::Screen::Creative(_) | mw_ui::Screen::Recipes(_) => {
                self.vui.ui.demo_item(self.cursor).is_some_and(|id| {
                    let key = self.vui.ui.items().get(id).key.as_str();
                    matches!(key, "crusher" | sample::CRUSHER)
                })
            }
            _ => false,
        }
    }

    pub(super) fn demo_orbit(&mut self, delta: glam::Vec2) -> bool {
        let Some(preview) = &mut self.demo else {
            return false;
        };
        preview.orbit.x = (preview.orbit.x + delta.x * 0.009).rem_euclid(std::f32::consts::TAU);
        preview.orbit.y = (preview.orbit.y + delta.y * 0.006).clamp(-1.4, 1.4);
        true
    }

    pub(super) fn tick_demo(&mut self, now: Instant) {
        if let Some(preview) = &mut self.demo {
            if self.game.vitals_view().dead {
                if let Trigger::Key(main) = preview.trigger {
                    self.demo_key_up = Some(main);
                }
                self.demo = None;
            } else if preview.playing && now >= preview.next_step {
                preview.step(true);
                preview.next_step = now + PLAYBACK_STEP;
            }
        }
    }
}
