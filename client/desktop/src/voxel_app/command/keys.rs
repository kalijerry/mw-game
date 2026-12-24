//! 指挥视角的键盘与鼠标键：按 `Console` 场景认键，再做对应的事。

use super::{outline, Play};
use mw_command::Area;
use mw_ui::keybinds::gamepad::{PadBinds, PadConsoleAction};
use mw_ui::{Action, ConsoleAction as Do, ConsoleHit, KeyBinds, PadFrame};
use winit::{event::MouseButton, keyboard::KeyCode as Key};

/// 这些全局动作在指挥视角里照常走原来的处理；其余全局动作会关掉指挥视角，不放行。
const PASS: [Action; 4] = [
    Action::HideHud,
    Action::DebugInfo,
    Action::Screenshot,
    Action::Fullscreen,
];

/// 指挥视角里一个键该怎么办。
#[derive(Debug, PartialEq, Eq)]
enum Input {
    Do(Do),
    /// 交给原来的处理。
    Pass,
    /// 吃掉，什么也不做。
    Ignore,
}

fn classify(binds: &KeyBinds, chord: &str) -> Input {
    match binds.console_hit(chord) {
        Some(ConsoleHit::Console(a)) => Input::Do(a),
        Some(ConsoleHit::Global(a)) if PASS.contains(&a) => Input::Pass,
        // Delete 是清标记的备用键，绑给了别的动作就不算。
        None if mw_keymap::split_chord(chord).3 == "Delete" => Input::Do(Do::ClearMark),
        _ => Input::Ignore,
    }
}

impl Play {
    /// 指挥视角里的键盘。返回 `true` 表示这个键已经用掉。
    pub(in crate::voxel_app) fn command_key(&mut self, key: Key, down: bool, repeat: bool) -> bool {
        let Some(v) = &self.command.view else {
            return false;
        };
        let name = format!("{key:?}");
        let input = classify(&self.vui.ui.ui.settings.keys, &self.input.chord(key));
        // 指挥视角里按下的键，松开时一定在这里撤销。
        let held = !down && v.held.iter().any(|h| h.0 == name);
        if input == Input::Pass && key != Key::Escape && !held {
            return false;
        }
        self.command.swallow = true;
        if key == Key::Escape {
            if down && !repeat {
                self.close_command();
            }
            return true;
        }
        if !down {
            self.console_release(&name);
        } else if let (false, Input::Do(action)) = (repeat, input) {
            self.console_press(name, action);
        }
        true
    }

    /// 指挥视角里的鼠标键。
    pub(in crate::voxel_app) fn command_mouse(&mut self, button: MouseButton, down: bool) -> bool {
        if self.command.view.is_none() {
            return false;
        }
        let name = crate::voxel_app::binds::mouse_name(button);
        if !down {
            self.console_release(&name);
        } else if let Input::Do(action) = classify(&self.vui.ui.ui.settings.keys, &name) {
            self.console_press(name, action);
        }
        true
    }

    /// 清空手柄平移输入（离开指挥台或界面打开时调用）。
    pub(in crate::voxel_app) fn clear_command_pad(&mut self) {
        self.command.pad_pan = (0.0, 0.0);
    }

    /// 指挥视角里的手柄输入：左摇杆平移，肩键转视角，下键标记，左键挖，上键填，右键离开。
    pub(in crate::voxel_app) fn command_pad(&mut self, pad: &PadFrame, binds: &PadBinds) {
        if self.command.view.is_none() {
            self.command.pad_pan = (0.0, 0.0);
            return;
        }
        self.command.pad_pan = pad.move_axis;
        if pad.console_pressed(binds, PadConsoleAction::Leave) {
            self.close_command();
            return;
        }
        let focus_cell = |v: &super::View| {
            let f = v.rig.focus();
            [
                f.x.floor() as mw_world::Coord,
                f.y.floor() as mw_world::Coord,
                f.z.floor() as mw_world::Coord,
            ]
        };
        if pad.console_pressed(binds, PadConsoleAction::TurnLeft) {
            if let Some(v) = &mut self.command.view {
                v.rig.rotate(-std::f32::consts::FRAC_PI_8);
            }
        }
        if pad.console_pressed(binds, PadConsoleAction::TurnRight) {
            if let Some(v) = &mut self.command.view {
                v.rig.rotate(std::f32::consts::FRAC_PI_8);
            }
        }
        if pad.console_pressed(binds, PadConsoleAction::Select) {
            if let Some(v) = &mut self.command.view {
                v.drag = v.hover.or_else(|| Some(focus_cell(v)));
            }
        }
        if pad.console_released(binds, PadConsoleAction::Select) {
            if let Some(v) = &mut self.command.view {
                if let Some(from) = v.drag.take() {
                    let to = v.hover.unwrap_or_else(|| focus_cell(v));
                    let area = Area::drag([from[0], from[2]], [to[0], to[2]]);
                    let ground = outline(&self.game, area, v.rig.focus().y);
                    if self.command.marks.add(area) {
                        self.command.ground.push((from[1], ground));
                    } else {
                        self.push_notice(mw_ui::i18n::tr("desk.command.marks_full"));
                    }
                }
            }
        }
        if pad.console_pressed(binds, PadConsoleAction::Dig) {
            self.command_order(Do::Dig);
        }
        if pad.console_pressed(binds, PadConsoleAction::Fill) {
            self.command_order(Do::Fill);
        }
    }

    fn console_press(&mut self, name: String, action: Do) {
        let Some(v) = &mut self.command.view else {
            return;
        };
        v.held.retain(|h| h.0 != name);
        v.held.push((name, action));
        match action {
            // 按住的动作由每帧的平移读取。
            Do::Forward | Do::Back | Do::Left | Do::Right => {}
            Do::TurnLeft => v.rig.rotate(-std::f32::consts::FRAC_PI_8),
            Do::TurnRight => v.rig.rotate(std::f32::consts::FRAC_PI_8),
            Do::TopView => v.rig.toggle_top(),
            Do::Select => v.drag = v.hover,
            Do::CancelDrag => v.drag = None,
            Do::ClearMark => {
                self.command.marks.pop();
                self.command.ground.pop();
            }
            order => self.command_order(order),
        }
    }

    /// 松开：拖框键松开时记下这块区域。
    fn console_release(&mut self, name: &str) {
        let Some(v) = &mut self.command.view else {
            return;
        };
        let Some(i) = v.held.iter().position(|h| h.0 == name) else {
            return;
        };
        if v.held.remove(i).1 != Do::Select {
            return;
        }
        if let (Some(from), Some(to)) = (v.drag.take(), v.hover) {
            let area = Area::drag([from[0], from[2]], [to[0], to[2]]);
            let ground = outline(&self.game, area, v.rig.focus().y);
            if self.command.marks.add(area) {
                self.command.ground.push((from[1], ground));
            } else {
                self.push_notice(mw_ui::i18n::tr("desk.command.marks_full"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_ui::CONSOLE_ACTIONS;

    #[test]
    fn default_keys_behave_as_before() {
        let keys = KeyBinds::default();
        for (chord, action) in [
            ("KeyW", Do::Forward),
            ("KeyS", Do::Back),
            ("KeyA", Do::Left),
            ("KeyD", Do::Right),
            ("KeyQ", Do::TurnLeft),
            ("KeyE", Do::TurnRight),
            ("KeyV", Do::TopView),
            ("MouseLeft", Do::Select),
            ("MouseRight", Do::CancelDrag),
            ("KeyX", Do::Dig),
            ("KeyF", Do::Fill),
            ("KeyG", Do::Level),
            ("KeyC", Do::CancelOrder),
            ("KeyK", Do::KeepSite),
            ("BracketLeft", Do::CutDown),
            ("BracketRight", Do::CutUp),
            ("Backslash", Do::CutReset),
            ("Minus", Do::LayersLess),
            ("Equal", Do::LayersMore),
            ("Backspace", Do::ClearMark),
            ("Delete", Do::ClearMark),
            // 按着修饰键时照样认单键。
            ("Shift+KeyW", Do::Forward),
        ] {
            assert_eq!(classify(&keys, chord), Input::Do(action), "{chord}");
        }
        assert_eq!(classify(&keys, "F2"), Input::Pass);
        assert_eq!(classify(&keys, "F11"), Input::Pass);
        // 聊天和地图会关掉指挥视角，仍然不放行。
        assert_eq!(classify(&keys, "KeyT"), Input::Ignore);
        assert_eq!(classify(&keys, "KeyM"), Input::Ignore);
        // 默认键之间不算撞键。
        for (action, ..) in CONSOLE_ACTIONS {
            assert!(
                keys.keymap().conflicts(&action.id()).is_empty(),
                "{action:?}"
            );
        }
    }

    #[test]
    fn a_rebound_dig_key_orders_and_the_old_one_does_nothing() {
        let mut keys = KeyBinds::default();
        keys.keymap_mut().bind(&Do::Dig.id(), "KeyY");
        assert_eq!(classify(&keys, "KeyY"), Input::Do(Do::Dig));
        assert_eq!(classify(&keys, "KeyX"), Input::Ignore);
        // 别的场景改键不影响指挥台。
        keys.rebind(Action::Forward, "ArrowUp");
        assert_eq!(classify(&keys, "KeyW"), Input::Do(Do::Forward));
        // Delete 绑给了指挥台动作，就按绑定来。
        keys.keymap_mut().bind(&Do::Fill.id(), "Delete");
        assert_eq!(classify(&keys, "Delete"), Input::Do(Do::Fill));
    }

    #[test]
    fn the_action_table_is_in_declaration_order() {
        for (i, (action, ..)) in CONSOLE_ACTIONS.iter().enumerate() {
            assert_eq!(*action as usize, i);
        }
    }
}
