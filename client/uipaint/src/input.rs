//! `egui` 输入事件到 `mw_ui::UiEvent` 的翻译器，统一透传完整修饰键与窗口热键。

use crate::fingers::Fingers;
use egui::{Event, Key as K, Modifiers, MouseWheelUnit, PointerButton, Pos2};
use mw_ui::{Button, Key, Modifiers as UiModifiers, UiEvent};

pub use crate::input_keys::{KeyBinding, KeyMap};

const DOUBLE_CLICK_SECONDS: f64 = 0.4;
const DOUBLE_CLICK_PIXELS: f32 = 6.0;

fn ui_mods(m: Modifiers) -> UiModifiers {
    UiModifiers {
        shift: m.shift,
        ctrl: m.ctrl,
        alt: m.alt,
    }
}

pub(crate) fn parse_key(name: &str) -> Option<K> {
    match name {
        "BracketLeft" => Some(K::OpenBracket),
        "BracketRight" => Some(K::CloseBracket),
        "Backslash" => Some(K::Backslash),
        "Semicolon" => Some(K::Semicolon),
        "Quote" => Some(K::Quote),
        "Backquote" => Some(K::Backtick),
        "Comma" => Some(K::Comma),
        "Period" => Some(K::Period),
        "Slash" => Some(K::Slash),
        "Minus" => Some(K::Minus),
        "Equal" => Some(K::Equals),
        "Space" => Some(K::Space),
        "Tab" => Some(K::Tab),
        "Backspace" => Some(K::Backspace),
        "Enter" => Some(K::Enter),
        "Insert" => Some(K::Insert),
        "Delete" => Some(K::Delete),
        "Home" => Some(K::Home),
        "End" => Some(K::End),
        "PageUp" => Some(K::PageUp),
        "PageDown" => Some(K::PageDown),
        "ArrowUp" => Some(K::ArrowUp),
        "ArrowDown" => Some(K::ArrowDown),
        "ArrowLeft" => Some(K::ArrowLeft),
        "ArrowRight" => Some(K::ArrowRight),
        other => {
            if let Some(letter) = other.strip_prefix("Key") {
                return (letter.len() == 1 && letter.as_bytes()[0].is_ascii_alphabetic())
                    .then(|| K::from_name(letter))
                    .flatten();
            }
            if other.starts_with("Digit") || other.starts_with("Numpad") {
                return K::from_name(other);
            }
            if let Some(num) = other.strip_prefix('F') {
                return (!num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| K::from_name(other))
                    .flatten();
            }
            K::from_name(other)
        }
    }
}

/// egui 输入事件到界面事件的翻译器。记住上一次点击以识别双击。
#[derive(Debug)]
pub struct Translator {
    pub keys: KeyMap,
    /// 当前是否打开了窗口界面；为真时优先匹配 `Scene::Window` 图鉴热键。
    pub window_open: bool,
    scale: f32,
    last_press: Option<(f64, Pos2)>,
    fingers: Fingers,
}

fn number(key: K) -> Option<u8> {
    [
        K::Num1,
        K::Num2,
        K::Num3,
        K::Num4,
        K::Num5,
        K::Num6,
        K::Num7,
        K::Num8,
        K::Num9,
    ]
    .iter()
    .position(|k| *k == key)
    .map(|i| i as u8 + 1)
}

impl Translator {
    pub fn new(scale: f32) -> Self {
        Self {
            keys: KeyMap::default(),
            window_open: false,
            scale: scale.max(0.5),
            last_press: None,
            fingers: Fingers::default(),
        }
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale.max(0.5);
    }

    /// `time` 为 egui 的单调时间（秒）。`typing` 为真时字母键作为文字输入。
    pub fn translate(&mut self, events: &[Event], time: f64, typing: bool) -> Vec<UiEvent> {
        self.translate_in(events, time, typing, self.window_open)
    }

    /// 显式指定当前是否处于窗口态，翻译本帧全部 egui 事件并透传修饰键。
    pub fn translate_in(
        &mut self,
        events: &[Event],
        time: f64,
        typing: bool,
        window_open: bool,
    ) -> Vec<UiEvent> {
        let mut out = Vec::new();
        let scale = self.scale;
        let at = move |p: Pos2| UiEvent::Move {
            x: p.x / scale,
            y: p.y / scale,
        };
        for ev in &self.fingers.rewrite(events, time) {
            match ev {
                Event::PointerMoved(p) => out.push(at(*p)),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                } => {
                    let mods = ui_mods(*modifiers);
                    if window_open && !typing && *pressed {
                        match button {
                            PointerButton::Extra1 => {
                                out.push(UiEvent::key_with_mods(Key::LookupBack, mods));
                                continue;
                            }
                            PointerButton::Extra2 => {
                                out.push(UiEvent::key_with_mods(Key::LookupForward, mods));
                                continue;
                            }
                            _ => {}
                        }
                    }
                    let b = match button {
                        PointerButton::Primary => Button::Left,
                        PointerButton::Secondary => Button::Right,
                        PointerButton::Middle => Button::Middle,
                        _ => continue,
                    };
                    out.push(at(*pos));
                    if !*pressed {
                        out.push(UiEvent::Release { button: b });
                    } else if self.is_double(b, time, *pos) {
                        out.push(UiEvent::DoubleClick { shift: mods.shift });
                    } else {
                        out.push(UiEvent::press(b, mods));
                    }
                }
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } => {
                    let lines = match unit {
                        MouseWheelUnit::Line => delta.y,
                        _ => delta.y / 40.0,
                    };
                    let steps = lines.abs().ceil() as i32;
                    if steps > 0 {
                        out.push(UiEvent::scroll(
                            -lines.signum() as i32 * steps,
                            ui_mods(*modifiers),
                        ));
                    }
                }
                Event::Text(t) if typing => out.extend(t.chars().map(UiEvent::Char)),
                Event::Ime(egui::ImeEvent::Commit(t)) if typing => {
                    out.extend(t.chars().map(UiEvent::Char))
                }
                Event::Paste(text) if !text.is_empty() => {
                    out.push(UiEvent::Paste(text.clone()));
                }
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    out.extend(self.key(*key, *repeat, *modifiers, typing, window_open));
                }
                _ => {}
            }
        }
        out
    }

    fn is_double(&mut self, button: Button, time: f64, pos: Pos2) -> bool {
        if button != Button::Left {
            return false;
        }
        let double = self.last_press.is_some_and(|(t, p)| {
            time - t <= DOUBLE_CLICK_SECONDS && (pos - p).length() <= DOUBLE_CLICK_PIXELS
        });
        self.last_press = if double { None } else { Some((time, pos)) };
        double
    }

    fn key(
        &self,
        key: K,
        repeat: bool,
        mods: Modifiers,
        typing: bool,
        window_open: bool,
    ) -> Option<UiEvent> {
        let mapped = match key {
            // 安卓的返回键与 Esc 相同：关掉当前窗口，或打开暂停菜单。
            K::Escape | K::BrowserBack if !repeat => Key::Escape,
            K::Backspace if typing => Key::Backspace,
            K::Backspace if !repeat => self
                .keys
                .resolve(K::Backspace, mods, window_open)
                .unwrap_or(Key::Backspace),
            K::Backspace => return None,
            K::A if typing && mods.command && !repeat => Key::SelectAll,
            K::Tab if !repeat => Key::Tab,
            K::Enter if !repeat => Key::Enter,
            K::ArrowLeft => Key::Left,
            K::ArrowRight => Key::Right,
            K::ArrowUp => Key::Up,
            K::ArrowDown => Key::Down,
            _ if typing || repeat => return None,
            k => match self.keys.resolve(k, mods, window_open) {
                Some(event) => event,
                None => Key::Number(number(k)?),
            },
        };
        Some(UiEvent::key_with_mods(mapped, ui_mods(mods)))
    }
}

#[cfg(test)]
mod paste_tests {
    use super::Translator;
    use egui::Event;
    use mw_ui::UiEvent;

    #[test]
    fn translates_egui_paste_event_to_ui_event_paste() {
        let mut t = Translator::new(1.0);
        let got = t.translate_in(
            &[
                Event::Paste("".into()),
                Event::Paste("{\"version\":1}".into()),
            ],
            0.1,
            false,
            true,
        );
        assert_eq!(got, vec![UiEvent::Paste("{\"version\":1}".into())]);
    }
}
