//! 体素局里手柄输入的分流、按场景采样与游戏快捷键触发，避免界面打开或切场景时误触发。
#![forbid(unsafe_code)]

use super::Play;
use mw_player::{FrameInput, MoveInput};
use mw_ui::keybinds::gamepad::PadScene;
use mw_ui::{Action, Key as UiKey, PadFrame, PadRoute, UiEvent};
use winit::keyboard::KeyCode as Key;

impl Play {
    /// 轮询手柄并按当前场景与界面状态分流；返回 `(pad_frame, scene, allow_gameplay)`。
    ///
    /// 当手柄改键页等待新键或任意界面/叠加层打开时，本方法会返回 `allow_gameplay = false`，
    /// 并将界面导航事件暂存到 `self.pad_ui`，严禁穿透到游戏世界操作。
    pub(super) fn poll_pad_route(&mut self, dt: f32) -> (PadFrame, PadScene, bool) {
        let scene = PadScene::from_scene(&self.key_scene().0);
        let access = self.vui.ui.ui.settings.accessibility.clone();
        let pad = self.pad.poll_in(scene, &access, dt);
        #[cfg(feature = "factory")]
        if self.demo.is_some() {
            return (pad, scene, false);
        }
        let listening_pad = self.vui.ui.ui.listening_pad();
        let flow_or_modal = self.vui.ui.ui.flow_open() || self.vui.ui.ui.preset_dialog_open();
        let ui_open = self.vui.ui.open() || flow_or_modal;
        let overlay_busy = self.overlay.captures();
        let route = self
            .pad
            .route(&pad, dt, listening_pad, ui_open || overlay_busy);
        let mut gameplay_pad = false;
        match route {
            PadRoute::Bind(button) => {
                self.vui.ui.ui.bind_pad(button);
                self.apply_settings();
                self.save_settings_now();
            }
            PadRoute::Ui(mut events) => {
                // 聊天/全屏地图占用时不要把手柄按键送入底层物品界面。
                if ui_open {
                    if self.vui.ui.ui.flow_open() {
                        events.extend(flow_stick_scroll(&pad));
                    }
                    self.pad_ui.extend(events);
                }
            }
            PadRoute::Gameplay => {
                gameplay_pad = true;
            }
        }
        let command_active = scene == PadScene::Console
            && self.command.active()
            && !ui_open
            && !overlay_busy
            && gameplay_pad;
        if command_active {
            if pad.pause_pressed {
                self.clear_command_pad();
                self.pad_ui.push(UiEvent::Key(UiKey::Escape));
            } else {
                let binds = self.vui.ui.ui.settings.pad_binds.clone();
                self.command_pad(&pad, &binds);
            }
        } else {
            self.clear_command_pad();
        }
        let active = self.locked && !ui_open && !overlay_busy && gameplay_pad && !command_active;
        if active {
            let drop_pressed = {
                let binds = &self.vui.ui.ui.settings.pad_binds;
                if pad.pause_pressed {
                    self.pad_ui.push(UiEvent::Key(UiKey::Escape));
                    false
                } else if pad.action_pressed_in(binds, scene, Action::Inventory) {
                    self.pad_ui.push(UiEvent::Key(UiKey::Inventory));
                    false
                } else if pad.action_pressed_in(binds, scene, Action::Recipes) {
                    self.pad_ui.push(UiEvent::Key(UiKey::Recipes));
                    false
                } else if pad.action_pressed_in(binds, scene, Action::SwapHands) {
                    self.pad_ui.push(UiEvent::Key(UiKey::SwapHands));
                    false
                } else {
                    pad.action_pressed_in(binds, scene, Action::Drop)
                }
            };
            if drop_pressed {
                self.throw_key();
            }
        }
        (pad, scene, active)
    }

    /// 采样本帧输入。鼠标增量、滚轮和单击事件取走后清零；非游玩状态严格归零防止穿透。
    pub(super) fn sample(&mut self, dt: f32) -> FrameInput {
        let (pad, scene, active) = self.poll_pad_route(dt);
        let touch = self.touch.take(std::time::Instant::now());
        let held = |k| self.keys.contains(&k);
        let axis = |a, b| i8::from(held(a)) as f32 - i8::from(held(b)) as f32;
        let settings = &self.vui.ui.ui.settings;
        let access = &settings.accessibility;
        let pad_binds = &settings.pad_binds;
        let mut mouse_delta = (std::mem::take(&mut self.mouse) + touch.look) * settings.sensitivity;
        if access.invert_mouse_y {
            mouse_delta.y = -mouse_delta.y;
        }
        if active {
            mouse_delta.x += pad.look_delta.0;
            mouse_delta.y += pad.look_delta.1;
        } else {
            mouse_delta = glam::Vec2::ZERO;
            self.pad.reset_latch();
        }
        let sneak_raw = active
            && (held(Key::ShiftLeft)
                || touch.sneak
                || pad.action_held_in(pad_binds, scene, Action::Sneak));
        let sprint_raw = active
            && (held(Key::ControlLeft)
                || touch.sprint
                || pad.action_held_in(pad_binds, scene, Action::Sprint));
        let attack_tap = std::mem::take(&mut self.attack_pressed);
        let attack_raw = active
            && (self.attack
                || attack_tap
                || touch.dig
                || pad.action_held_in(pad_binds, scene, Action::Attack));
        let use_raw = active && (self.using || pad.action_held_in(pad_binds, scene, Action::Use));
        let sneak = self.pad.latch_update(
            access,
            sneak_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Sneak,
        );
        let sprint = self.pad.latch_update(
            access,
            sprint_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Sprint,
        );
        let attack_held = self.pad.latch_update(
            access,
            attack_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Attack,
        );
        let use_held = self.pad.latch_update(
            access,
            use_raw,
            mw_ui::keybinds::accessibility::LatchSlot::Use,
        );
        let sprint_tap = std::mem::take(&mut self.sprint_tap)
            || pad.action_pressed_in(pad_binds, scene, Action::Sprint);
        let use_tap = std::mem::take(&mut self.use_pressed)
            || pad.action_pressed_in(pad_binds, scene, Action::Use);
        let forward =
            (axis(Key::KeyW, Key::KeyS) + pad.move_axis.1 + touch.walk.y).clamp(-1.0, 1.0);
        let right = (axis(Key::KeyD, Key::KeyA) + pad.move_axis.0 + touch.walk.x).clamp(-1.0, 1.0);
        let jump = active
            && (held(Key::Space)
                || touch.jump
                || pad.action_held_in(pad_binds, scene, Action::Jump));
        let mut raw_scroll = std::mem::take(&mut self.scroll);
        // 联机时只有服务端认的创造或旁观身份才能按高速飞，否则会被拉回。
        let fast = self.vui.ui.mode().has_flight() || self.game.omni_flight();
        self.game.set_cruise(self.net.is_none() || fast);
        let alive = !self.game.vitals_view().dead;
        let pad_dash = scene == PadScene::Flight
            && pad.action_held_in(pad_binds, PadScene::Flight, Action::Dash);
        self.game
            .set_dash(active && alive && (held(Key::AltLeft) || pad_dash));
        self.game
            .set_chain_held(active && alive && held(Key::Backquote));
        self.overlay.set_chain_count(self.game.chain_preview());
        // 按住调速键时鼠标左右和滚轮归速度条，镜头不动。
        let tuning = active && alive && held(Key::KeyX) && self.game.can_tune_flight();
        self.tune_flight(tuning, &mut mouse_delta, &mut raw_scroll);
        mouse_delta *= self.step_frame_zoom(dt, active && alive, use_held);
        let raw_slot = self.slot.take();
        let pad_step = if scene == PadScene::Vehicle {
            0
        } else {
            pad.hotbar_step
        };
        FrameInput {
            mouse_delta,
            movement: if active {
                MoveInput {
                    forward,
                    right,
                    jump,
                    sprint,
                    sneak,
                }
            } else {
                MoveInput::default()
            },
            sprint_pressed: active && sprint_tap,
            // 开关式按键也要松开：菜单开着时不能接着挖、接着用。
            attack_held: active && attack_held,
            creative_break: false,
            holds_weapon: false,
            use_pressed: active && use_tap,
            use_held: active && use_held,
            scroll: if active { raw_scroll + pad_step } else { 0 },
            slot_key: if active { raw_slot } else { None },
            holds_block: true,
            hands_empty: false,
            block_passable: false,
            held_tool: None,
        }
    }
}

/// 工艺树/BOM 浮层打开时，将右摇杆纵向推拉映射为缩放/滚动事件。
fn flow_stick_scroll(pad: &PadFrame) -> Option<UiEvent> {
    if pad.look_delta.1.abs() < 0.45 {
        return None;
    }
    Some(UiEvent::Scroll(if pad.look_delta.1 > 0.0 { 1 } else { -1 }))
}

#[cfg(test)]
mod tests {
    use super::flow_stick_scroll;
    use crate::voxel_app::gamepad::{GamepadInput, PadBackend};
    use mw_ui::keybinds::accessibility::Accessibility;
    use mw_ui::keybinds::gamepad::{PadBinds, PadConsoleAction, PadScene};
    use mw_ui::{Action, PadButton, PadFrame, PadState, UiEvent};
    use std::cell::Cell;
    use std::rc::Rc;

    struct MockPad(Rc<Cell<PadState>>);
    impl PadBackend for MockPad {
        fn poll(&mut self) -> PadState {
            self.0.get()
        }
    }

    #[test]
    fn flow_stick_scroll_maps_vertical_look_and_ignores_deadzone() {
        let mut frame = PadFrame::default();
        assert_eq!(flow_stick_scroll(&frame), None);
        frame.look_delta = (0.0, -0.8);
        assert_eq!(flow_stick_scroll(&frame), Some(UiEvent::Scroll(-1)));
        frame.look_delta = (0.0, 0.8);
        assert_eq!(flow_stick_scroll(&frame), Some(UiEvent::Scroll(1)));
    }

    #[test]
    fn same_button_triggers_each_scene_action_and_switch_clears_held_state() {
        let state = Rc::new(Cell::new(PadState {
            connected: true,
            ..PadState::default()
        }));
        let mut pad = GamepadInput::with_backend(Box::new(MockPad(state.clone())));
        let cfg = Accessibility::default();
        let binds = PadBinds::default_binds();

        let press = |btn| {
            let mut s = PadState {
                connected: true,
                ..PadState::default()
            };
            s.set_button(btn, true);
            s
        };

        // 步行下按住 South：触发 Jump，且不触发指挥台标记。
        state.set(press(PadButton::South));
        let f_walk = pad.poll_in(PadScene::Walk, &cfg, 0.016);
        assert!(f_walk.action_pressed_in(&binds, PadScene::Walk, Action::Jump));
        assert!(f_walk.action_held_in(&binds, PadScene::Walk, Action::Jump));

        // 仍按住 South 切到驾驶：残留按住状态必须被抑制，不得触发刹车/上升。
        let f_veh_suppressed = pad.poll_in(PadScene::Vehicle, &cfg, 0.016);
        assert!(f_veh_suppressed.held.is_empty());
        assert!(f_veh_suppressed.pressed.is_empty());

        // 松开后再按 South：在驾驶场景正常触发。
        state.set(PadState {
            connected: true,
            ..PadState::default()
        });
        let f_veh_rel = pad.poll_in(PadScene::Vehicle, &cfg, 0.016);
        assert!(f_veh_rel.released.is_empty());
        state.set(press(PadButton::South));
        let f_veh = pad.poll_in(PadScene::Vehicle, &cfg, 0.016);
        assert!(f_veh.action_pressed_in(&binds, PadScene::Vehicle, Action::Jump));

        // 仍按住 South 切到指挥台：同样被抑制，松开后再按触发标记。
        let f_cmd_suppressed = pad.poll_in(PadScene::Console, &cfg, 0.016);
        assert!(f_cmd_suppressed.held.is_empty());
        state.set(PadState {
            connected: true,
            ..PadState::default()
        });
        pad.poll_in(PadScene::Console, &cfg, 0.016);
        state.set(press(PadButton::South));
        let f_cmd = pad.poll_in(PadScene::Console, &cfg, 0.016);
        assert!(f_cmd.console_pressed(&binds, PadConsoleAction::Select));
    }
}
