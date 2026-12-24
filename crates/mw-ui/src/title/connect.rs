//! 联机登录页：状态、记住登录、协议选择与提交校验。

use super::action::{ConnectMode, TitleAction};
use super::Title;
use crate::ui_audio::UiSound;

/// 各栏的字符上限：地址、房间码、账号、密码、邀请码、中继地址。
pub(super) const LIMITS: [usize; 6] = [64, 64, 16, 64, 32, 64];
pub(super) const ADDR: usize = 0;
pub(super) const ROOM: usize = 1;
pub(super) const NAME: usize = 2;
pub(super) const PASSWORD: usize = 3;
pub(super) const INVITE: usize = 4;
pub(super) const FOCUS_RELAY: usize = 5;
pub(super) const FOCUS_ADVANCED: usize = 6;
pub(super) const FOCUS_MODE: usize = 7;
pub(super) const FOCUS_LOGIN: usize = 8;
pub(super) const FOCUS_REGISTER: usize = 9;
pub(super) const FOCUS_BACK: usize = 10;
/// 局域网列表第一行；之后每行加一。
pub(super) const FOCUS_LAN: usize = 11;

pub(super) const LABELS: [&str; 5] = [
    "ui.title.connect_addr",
    "ui.title.connect_room",
    "ui.title.connect_name",
    "ui.title.connect_password",
    "ui.title.connect_invite",
];
pub(super) const HINTS: [&str; 5] = [
    "ui.title.connect_addr_hint",
    "ui.title.connect_room_hint",
    "ui.title.connect_name_hint",
    "ui.title.connect_password_hint",
    "ui.title.connect_invite_hint",
];
pub(super) const MODES: [ConnectMode; 3] = [ConnectMode::Auto, ConnectMode::Quic, ConnectMode::Tcp];

impl Title {
    /// 预填上次进过的服务器（或 `room:...` 房间码键）和账号；这台电脑记着它的登录时，或局域网开放的世界没设密码时，密码留空即可进入。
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
    pub(super) fields: [String; 5],
    pub(super) relay: String,
    remembered: Option<(String, String)>,
    pub(super) modes: Vec<(String, ConnectMode)>,
    pub(super) chosen: Option<ConnectMode>,
    pub(super) advanced: bool,
    pub(super) focus: usize,
    pub(super) error_key: Option<&'static str>,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    /// 局域网里听到的世界。
    pub(super) found: Vec<super::LanEntry>,
    pub(super) privacy_toggled: bool,
    pub(super) sounds: Vec<UiSound>,
}

impl ConnectPage {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            fields: Default::default(),
            relay: String::new(),
            remembered: None,
            modes: Vec::new(),
            chosen: None,
            advanced: false,
            focus: ADDR,
            error_key: None,
            size,
            pointer: (0.0, 0.0),
            found: Vec::new(),
            privacy_toggled: false,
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
        if let Some(room) = addr.strip_prefix("room:") {
            self.fields[ADDR].clear();
            self.fields[ROOM] = room.to_owned();
        } else {
            self.fields[ADDR] = addr.to_owned();
            self.fields[ROOM].clear();
        }
        self.fields[NAME] = name.to_owned();
        self.remembered = Some((addr.to_owned(), name.to_owned()));
    }

    pub(super) fn reset(&mut self) {
        self.fields[PASSWORD].clear();
        self.error_key = None;
        self.chosen = None;
        self.focus = if self.fields[ADDR].is_empty() && self.fields[ROOM].is_empty() {
            ADDR
        } else if self.fields[NAME].is_empty() {
            NAME
        } else {
            PASSWORD
        };
    }

    fn current_key(&self) -> String {
        let room = self.fields[ROOM].trim();
        if !room.is_empty() {
            format!("room:{room}")
        } else {
            self.fields[ADDR].trim().to_owned()
        }
    }

    pub(super) fn is_remembered(&self) -> bool {
        let key = self.current_key();
        self.remembered
            .as_ref()
            .is_some_and(|(addr, name)| *addr == key && name == self.fields[NAME].trim())
    }

    pub(super) fn mode(&self) -> ConnectMode {
        if !self.fields[ROOM].trim().is_empty() {
            return ConnectMode::Quic;
        }
        let addr = self.fields[ADDR].trim();
        let saved = self.modes.iter().find(|(a, _)| a == addr);
        self.chosen.or(saved.map(|(_, m)| *m)).unwrap_or_default()
    }

    pub(super) fn shows_mode(&self) -> bool {
        self.fields[ROOM].trim().is_empty() && (self.advanced || self.mode() != ConnectMode::Auto)
    }

    pub(super) fn focus_order(&self) -> Vec<usize> {
        let mut order = vec![ADDR, ROOM, NAME, PASSWORD, INVITE, FOCUS_ADVANCED];
        if self.shows_mode() {
            order.push(FOCUS_MODE);
        }
        if self.advanced {
            order.push(FOCUS_RELAY);
        }
        order.extend([FOCUS_LOGIN, FOCUS_REGISTER]);
        order.extend((0..self.found.len()).map(|i| FOCUS_LAN + i));
        order.push(FOCUS_BACK);
        order
    }

    pub(super) fn step_focus(&mut self, delta: isize) {
        let order = self.focus_order();
        let pos = order.iter().position(|&i| i == self.focus).unwrap_or(0) as isize;
        let next = (pos + delta).rem_euclid(order.len() as isize) as usize;
        self.focus = order[next];
    }

    pub(super) fn submit(&mut self, register: bool) -> Vec<TitleAction> {
        let addr = self.fields[ADDR].trim().to_owned();
        let room_code = self.fields[ROOM].trim().to_owned();
        let name = self.fields[NAME].trim().to_owned();
        let password = self.fields[PASSWORD].clone();
        let missing = if addr.is_empty() && room_code.is_empty() {
            Some((ADDR, "ui.title.connect_err_addr"))
        } else if name.is_empty() {
            Some((NAME, "ui.title.connect_err_name"))
        } else if password.is_empty() && register {
            // 登录可以空密码：记住过的用凭证，局域网开放的世界不要密码。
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
            room_code,
            relay_addr: self.relay.trim().to_owned(),
            name,
            password,
            invite: self.fields[INVITE].trim().to_owned(),
            register,
            mode: self.mode(),
        }]
    }
}
