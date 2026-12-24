//! 从 `pad_adapter` 拆出：`hysteresis`、`notify_keyboard_mouse`、`reset` 等。

use super::*;

impl PadAdapter {
    /// 返回当前扳机滞回宽度。
    pub fn hysteresis(&self) -> f32 {
        self.hysteresis
    }

    /// 收到键鼠输入事件时调用，将提示模式切回键鼠。
    pub fn notify_keyboard_mouse(&mut self) {
        self.prompt_mode = InputPromptMode::KeyboardMouse;
    }

    /// 返回当前手柄场景。
    pub fn scene(&self) -> PadScene {
        self.scene
    }

    /// 切换手柄场景；场景变化时抑制当前仍按住的按键与扳机直到松开，避免残留或误触发。
    pub fn set_scene(&mut self, scene: PadScene) -> bool {
        if self.scene == scene {
            return false;
        }
        self.scene = scene;
        for (s, prev) in self.suppressed.iter_mut().zip(self.prev_buttons.iter_mut()) {
            if *prev {
                *s = true;
                *prev = false;
            }
        }
        true
    }

    /// 清空按住与扳机滞回状态，用于断开、暂停或窗口失焦。
    pub fn reset(&mut self) {
        self.prev_buttons = [false; 16];
        self.suppressed = [false; 16];
        self.triggers = [false; 2];
    }

    /// 根据本帧手柄快照与可达性配置推进状态机并返回整形输入。
    pub fn update(&mut self, state: &PadState, cfg: &Accessibility, dt: f32) -> PadFrame {
        if !state.connected {
            let disconnected = self.connected;
            if disconnected {
                self.connected = false;
                self.reset();
            }
            return PadFrame {
                disconnected,
                ..PadFrame::default()
            };
        }
        self.connected = true;
        let cfg = cfg.clone().clamped();
        let dt = finite_clamp(dt, 0.0, f32::MAX, 0.0);
        let move_axis = radial_deadzone(state.left_stick.0, state.left_stick.1, cfg.stick_deadzone);
        let look_raw =
            radial_deadzone(state.right_stick.0, state.right_stick.1, cfg.stick_deadzone);
        let look_y = if cfg.invert_pad_y {
            -look_raw.1
        } else {
            look_raw.1
        };
        let look_delta = (
            look_raw.0 * self.look_speed * dt,
            look_y * self.look_speed * dt,
        );
        let mut curr = state.buttons;
        let raw_triggers = [
            (state.left_trigger, PadButton::LeftTrigger),
            (state.right_trigger, PadButton::RightTrigger),
        ];
        for (i, (val, btn)) in raw_triggers.into_iter().enumerate() {
            self.triggers[i] = trigger_active(
                val,
                self.triggers[i],
                cfg.trigger_threshold,
                self.hysteresis,
            );
            curr[button_index(btn)] |= self.triggers[i];
        }

        let mut frame = PadFrame {
            move_axis,
            look_delta,
            ..PadFrame::default()
        };
        for &button in &ALL_BUTTONS {
            let idx = button_index(button);
            let raw_now = curr[idx];
            if self.suppressed[idx] {
                if !raw_now {
                    self.suppressed[idx] = false;
                }
                self.prev_buttons[idx] = false;
                continue;
            }
            let now = raw_now;
            let was = self.prev_buttons[idx];
            if now {
                frame.held.push(button);
            }
            if now && !was {
                frame.pressed.push(button);
            } else if !now && was {
                frame.released.push(button);
            }
            self.prev_buttons[idx] = now;
        }

        if !frame.held.is_empty() || move_axis != (0.0, 0.0) || look_raw != (0.0, 0.0) {
            self.prompt_mode = InputPromptMode::Gamepad;
        }
        let prev_slot = i32::from(frame.pressed.contains(&PadButton::LeftBumper));
        let next_slot = i32::from(frame.pressed.contains(&PadButton::RightBumper));
        frame.hotbar_step = next_slot - prev_slot;
        frame.pause_pressed = frame.pressed.contains(&PadButton::Start);
        frame
    }
}
