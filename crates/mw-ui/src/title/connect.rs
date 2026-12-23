//! 联机登录页：完整焦点闭环（4 输入框 ↔ 高级协议分段器 ↔ 登录/注册/返回）与记住登录状态。

use super::action::{ConnectMode, TitleAction};
use super::Title;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;
use crate::widgets::segment_rects;

/// 各栏的字符上限：地址、账号、密码、邀请码。
const LIMITS: [usize; 4] = [64, 16, 64, 32];
pub(super) const ADDR: usize = 0;
pub(super) const NAME: usize = 1;
pub(super) const PASSWORD: usize = 2;
const INVITE: usize = 3;
pub(super) const FOCUS_ADVANCED: usize = 4;
pub(super) const FOCUS_MODE: usize = 5;
pub(super) const FOCUS_LOGIN: usize = 6;
pub(super) const FOCUS_REGISTER: usize = 7;
pub(super) const FOCUS_BACK: usize = 8;
/// 局域网列表第一行；之后每行加一。
pub(super) const FOCUS_LAN: usize = 9;

pub(super) const LABELS: [&str; 4] = [
    "ui.title.connect_addr",
    "ui.title.connect_name",
    "ui.title.connect_password",
    "ui.title.connect_invite",
];
pub(super) const HINTS: [&str; 4] = [
    "ui.title.connect_addr_hint",
    "ui.title.connect_name_hint",
    "ui.title.connect_password_hint",
    "ui.title.connect_invite_hint",
];
pub(super) const MODES: [ConnectMode; 3] = [ConnectMode::Auto, ConnectMode::Quic, ConnectMode::Tcp];

impl Title {
    /// 预填上次进过的服务器和账号；这台电脑记着它的登录时，密码留空即可进入。
    pub fn with_login(mut self, addr: &str, name: &str) -> Self {
        self.connect.remember(addr, name);
        self
    }

    /// 各个记住过的服务器上次用的协议；填到这个地址时沿用。
    pub fn with_server_modes(mut self, modes: Vec<(String, ConnectMode)>) -> Self {
        self.connect.modes = modes;
        self
    }
}

pub(super) struct ConnectPage {
    pub(super) fields: [String; 4],
    remembered: Option<(String, String)>,
    pub(super) modes: Vec<(String, ConnectMode)>,
    chosen: Option<ConnectMode>,
    pub(super) advanced: bool,
    pub(super) focus: usize,
    pub(super) error_key: Option<&'static str>,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    /// 局域网里听到的世界。
    pub(super) found: Vec<super::LanEntry>,
    sounds: Vec<UiSound>,
}

impl ConnectPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            fields: Default::default(),
            remembered: None,
            modes: Vec::new(),
            chosen: None,
            advanced: false,
            focus: ADDR,
            error_key: None,
            size,
            pointer: (0.0, 0.0),
            found: Vec::new(),
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    pub(super) fn remember(&mut self, addr: &str, name: &str) {
        self.fields[ADDR] = addr.to_owned();
        self.fields[NAME] = name.to_owned();
        self.remembered = Some((addr.to_owned(), name.to_owned()));
    }

    pub(super) fn reset(&mut self) {
        self.fields[PASSWORD].clear();
        self.error_key = None;
        self.chosen = None;
        self.focus = if self.fields[ADDR].is_empty() {
            ADDR
        } else if self.fields[NAME].is_empty() {
            NAME
        } else {
            PASSWORD
        };
    }

    pub(super) fn is_remembered(&self) -> bool {
        self.remembered.as_ref().is_some_and(|(addr, name)| {
            addr == self.fields[ADDR].trim() && name == self.fields[NAME].trim()
        })
    }

    pub(super) fn mode(&self) -> ConnectMode {
        let addr = self.fields[ADDR].trim();
        let saved = self.modes.iter().find(|(a, _)| a == addr);
        self.chosen.or(saved.map(|(_, m)| *m)).unwrap_or_default()
    }

    pub(super) fn shows_mode(&self) -> bool {
        self.advanced || self.mode() != ConnectMode::Auto
    }

    fn focus_order(&self) -> Vec<usize> {
        let mut order = vec![0, 1, 2, 3, FOCUS_ADVANCED];
        if self.shows_mode() {
            order.push(FOCUS_MODE);
        }
        order.extend([FOCUS_LOGIN, FOCUS_REGISTER]);
        order.extend((0..self.found.len()).map(|i| FOCUS_LAN + i));
        order.push(FOCUS_BACK);
        order
    }

    fn step_focus(&mut self, delta: isize) {
        let order = self.focus_order();
        let pos = order.iter().position(|&i| i == self.focus).unwrap_or(0) as isize;
        let next = (pos + delta).rem_euclid(order.len() as isize) as usize;
        self.focus = order[next];
    }

    fn push_char(&mut self, c: char) {
        if c.is_control() || self.focus >= self.fields.len() {
            return;
        }
        let buf = &mut self.fields[self.focus];
        if buf.chars().count() < LIMITS[self.focus] {
            buf.push(c);
            self.error_key = None;
        }
    }

    pub(super) fn submit(&mut self, register: bool) -> Vec<TitleAction> {
        let addr = self.fields[ADDR].trim().to_owned();
        let name = self.fields[NAME].trim().to_owned();
        let password = self.fields[PASSWORD].clone();
        let missing = if addr.is_empty() {
            Some((ADDR, "ui.title.connect_err_addr"))
        } else if name.is_empty() {
            Some((NAME, "ui.title.connect_err_name"))
        } else if password.is_empty() && register {
            // 登录可以不填密码：局域网开放的世界默认没有密码。
            Some((PASSWORD, "ui.title.connect_err_password"))
        } else {
            None
        };
        if let Some((field, key)) = missing {
            self.focus = field;
            self.error_key = Some(key);
            self.sounds.push(UiSound::Denied);
            return vec![];
        }
        self.error_key = None;
        self.sounds.push(UiSound::Click);
        vec![TitleAction::ConnectServer {
            addr,
            name,
            password,
            invite: self.fields[INVITE].trim().to_owned(),
            register,
            mode: self.mode(),
        }]
    }

    pub(super) fn event(&mut self, ev: &UiEvent) -> (Vec<TitleAction>, bool) {
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return (vec![], true);
            }
            UiEvent::Key(Key::Tab) => {
                if self.focus < self.fields.len() {
                    self.focus = (self.focus + 1) % self.fields.len();
                } else {
                    self.step_focus(1);
                }
            }
            UiEvent::Key(Key::Up) => self.step_focus(-1),
            UiEvent::Key(Key::Down) => self.step_focus(1),
            UiEvent::Key(Key::Left | Key::Right) => {
                let delta: isize = if *ev == UiEvent::Key(Key::Left) {
                    -1
                } else {
                    1
                };
                if self.focus == FOCUS_MODE && self.shows_mode() {
                    let cur = MODES.iter().position(|&m| m == self.mode()).unwrap_or(0) as isize;
                    let next = (cur + delta).rem_euclid(MODES.len() as isize) as usize;
                    self.chosen = Some(MODES[next]);
                    self.sounds.push(UiSound::Tab);
                } else if self.focus >= FOCUS_ADVANCED {
                    self.step_focus(delta);
                }
            }
            UiEvent::Key(Key::Enter) => match self.focus {
                FOCUS_ADVANCED => {
                    self.advanced = !self.advanced;
                    self.sounds.push(UiSound::Toggle(self.advanced));
                }
                FOCUS_MODE => {
                    self.chosen = Some(self.mode().next());
                    self.error_key = None;
                    self.sounds.push(UiSound::Tab);
                }
                FOCUS_REGISTER => return (self.submit(true), false),
                FOCUS_BACK => {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
                i if i >= FOCUS_LAN => return (self.pick_lan(i - FOCUS_LAN), false),
                _ => return (self.submit(false), false),
            },
            UiEvent::Key(Key::Backspace) if self.focus < self.fields.len() => {
                self.fields[self.focus].pop();
                self.error_key = None;
            }
            UiEvent::Char(c) => self.push_char(c),
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let [login, register, back] = self.buttons();
                let [toggle, mode] = self.advanced_buttons();
                let row = (0..self.found.len()).find(|&i| self.lan_row(i).contains(x, y));
                if let Some(i) = row {
                    self.sounds.push(UiSound::Click);
                    return (self.pick_lan(i), false);
                }
                if toggle.contains(x, y) {
                    self.advanced = !self.advanced;
                    self.sounds.push(UiSound::Toggle(self.advanced));
                } else if self.shows_mode() && mode.contains(x, y) {
                    let rects = segment_rects(mode, MODES.len());
                    let clicked = rects
                        .iter()
                        .position(|r| x >= r.x && x < r.right())
                        .map(|i| MODES[i]);
                    let next = match clicked {
                        Some(m) if m != self.mode() => m,
                        _ => self.mode().next(),
                    };
                    self.chosen = Some(next);
                    self.error_key = None;
                    self.sounds.push(UiSound::Click);
                } else if let Some(i) = (0..4).find(|&i| self.field_rect(i).contains(x, y)) {
                    self.focus = i;
                    self.sounds.push(UiSound::Click);
                } else if login.contains(x, y) {
                    return (self.submit(false), false);
                } else if register.contains(x, y) {
                    return (self.submit(true), false);
                } else if back.contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return (vec![], true);
                }
            }
            _ => {}
        }
        (vec![], false)
    }
}
