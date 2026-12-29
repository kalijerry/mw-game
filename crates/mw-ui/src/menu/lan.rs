//! 暂停菜单里的“对局域网开放”页：填用户名和可选的密码开放，开着时看地址和在场的人。
//!
//! 这里只管输入和显示；开服、关服由装配入口处理 [`UiAction::LanOpen`] 与 [`UiAction::LanClose`]，
//! 再用 [`LanStatus`] 把结果交回来。

use super::{Menu, Page};
use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{is_left_press, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

/// 宿主给界面的开放状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanStatus {
    /// 开着时别人要填的地址；`None` 表示没开。
    pub address: Option<String>,
    /// 这次开放有没有允许作弊。
    pub cheats: bool,
    /// 现在在游戏里的局域网玩家。
    pub players: Vec<String>,
    /// 记住的房主用户名。
    pub name: String,
    /// 上一次开放失败的原因。
    pub error: Option<String>,
}

impl LanStatus {
    /// 是否开着。
    pub fn is_open(&self) -> bool {
        self.address.is_some()
    }
}

/// 页面状态。
#[derive(Default)]
pub(super) struct LanPage {
    pub(super) status: LanStatus,
    pub(super) name: String,
    pub(super) password: String,
    /// “允许作弊”开关，默认关。
    pub(super) cheats: bool,
    pub(super) focus: usize,
    /// 本地查出的输入问题。
    pub(super) problem: Option<&'static str>,
}

pub(super) const NAME: usize = 0;
pub(super) const PASSWORD: usize = 1;
pub(super) const CHEATS: usize = 2;
const WIDTH: f32 = 360.0;
const HEIGHT: f32 = 306.0;

fn valid_name(name: &str) -> bool {
    (2..=16).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

impl LanPage {
    pub(super) fn set(&mut self, status: LanStatus) {
        if self.name.is_empty() {
            self.name.clone_from(&status.name);
        }
        if status.is_open() != self.status.is_open() {
            self.focus = 0;
        }
        self.status = status;
    }

    /// 可点可聚焦的几项：开着时是关闭和返回，没开时还有两个输入框和作弊开关。
    pub(super) fn count(&self) -> usize {
        if self.status.is_open() {
            2
        } else {
            5
        }
    }

    pub(super) fn typing(&self) -> bool {
        !self.status.is_open() && self.focus <= PASSWORD
    }

    pub(super) fn panel(size: (f32, f32)) -> Rect {
        let w = WIDTH.min((size.0 - 16.0).max(200.0));
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - HEIGHT) / 2.0).floor().max(0.0),
            w,
            HEIGHT,
        )
    }

    /// 第 `i` 项占的位置。
    pub(super) fn item(&self, size: (f32, f32), i: usize) -> Rect {
        let p = Self::panel(size);
        let w = p.w - 2.0 * PAD;
        let half = (w - 8.0) / 2.0;
        let y = p.bottom() - PAD - 30.0;
        match self.count() - i {
            2 => Rect::new(p.x + PAD, y, half, 30.0),
            1 => Rect::new(p.x + PAD + half + 8.0, y, half, 30.0),
            _ if i == CHEATS => Rect::new(p.x + PAD, p.y + 144.0, w, 26.0),
            _ => Rect::new(p.x + PAD, p.y + 58.0 + i as f32 * 52.0, w, 26.0),
        }
    }

    fn submit(&mut self) -> Vec<UiAction> {
        let name = self.name.trim().to_owned();
        if !valid_name(&name) {
            self.problem = Some("ui.lan.bad_name");
            self.focus = NAME;
            return vec![];
        }
        self.problem = None;
        vec![UiAction::LanOpen {
            name,
            password: self.password.clone(),
            cheats: self.cheats,
        }]
    }

    fn field(&mut self) -> Option<&mut String> {
        match self.focus {
            _ if self.status.is_open() => None,
            NAME => Some(&mut self.name),
            PASSWORD => Some(&mut self.password),
            _ => None,
        }
    }
}

impl Menu {
    /// 换上开放状态；`None` 表示这个世界不能开放（不由本机服务端运行），菜单里不出现这一项。
    pub fn set_lan(&mut self, status: Option<LanStatus>) {
        match status {
            Some(status) => self.lan.get_or_insert_with(Default::default).set(status),
            None => self.lan = None,
        }
    }

    /// 第 `focus` 项被点或按了回车。
    fn lan_choose(&mut self, focus: usize) -> Vec<UiAction> {
        let Some(lan) = &mut self.lan else {
            return vec![];
        };
        lan.focus = focus;
        let last = lan.count() - 1;
        if focus == last {
            self.sounds.push(UiSound::Back);
            self.page = Page::Main;
            return vec![];
        }
        let open = lan.status.is_open();
        if open {
            self.sounds.push(UiSound::Click);
            return vec![UiAction::LanClose];
        }
        self.sounds.push(UiSound::Click);
        if focus == CHEATS {
            lan.cheats = !lan.cheats;
            return vec![];
        }
        // 在输入框里按回车等于开放；点到输入框只是选中它。
        if focus == last - 1 {
            lan.submit()
        } else {
            vec![]
        }
    }

    pub(super) fn lan_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let size = self.size;
        let Some(lan) = &mut self.lan else {
            self.page = Page::Main;
            return vec![];
        };
        let count = lan.count();
        match *ev {
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                self.page = Page::Main;
            }
            UiEvent::Key(Key::Tab | Key::Down) => lan.focus = (lan.focus + 1) % count,
            UiEvent::Key(Key::Up) => lan.focus = (lan.focus + count - 1) % count,
            UiEvent::Key(Key::Enter) => {
                if lan.typing() {
                    return lan.submit();
                }
                let focus = lan.focus;
                return self.lan_choose(focus);
            }
            UiEvent::Key(Key::Backspace) => {
                if let Some(field) = lan.field() {
                    field.pop();
                }
            }
            UiEvent::Char(c) if !c.is_control() => {
                let limit = if lan.focus == NAME { 16 } else { 64 };
                if let Some(field) = lan.field() {
                    if field.chars().count() < limit {
                        field.push(c);
                        lan.problem = None;
                    }
                }
            }
            _ if is_left_press(ev) => {
                let (x, y) = self.pointer;
                if let Some(i) = (0..count).find(|&i| lan.item(size, i).contains(x, y)) {
                    return self.lan_choose(i);
                }
            }
            _ => {}
        }
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn menu(address: Option<&str>) -> Menu {
        let mut m = Menu::new((800.0, 600.0), Settings::default());
        m.set_lan(Some(LanStatus {
            address: address.map(str::to_owned),
            ..LanStatus::default()
        }));
        m.page = Page::Lan;
        m
    }

    #[test]
    fn a_name_is_required_and_the_password_is_not() {
        let mut m = menu(None);
        assert!(m.typing());
        assert!(m.event(&UiEvent::Key(Key::Enter)).is_empty());
        for c in "林间".chars() {
            m.event(&UiEvent::Char(c));
        }
        let open = UiAction::LanOpen {
            name: "林间".into(),
            password: String::new(),
            cheats: false,
        };
        assert_eq!(m.event(&UiEvent::Key(Key::Enter)), [open]);
    }

    #[test]
    fn cheats_are_off_until_ticked() {
        let mut m = menu(None);
        for c in "林间".chars() {
            m.event(&UiEvent::Char(c));
        }
        m.event(&UiEvent::Key(Key::Down));
        m.event(&UiEvent::Key(Key::Down));
        assert!(!m.typing());
        assert!(m.event(&UiEvent::Key(Key::Enter)).is_empty());
        m.event(&UiEvent::Key(Key::Down));
        let open = UiAction::LanOpen {
            name: "林间".into(),
            password: String::new(),
            cheats: true,
        };
        assert_eq!(m.event(&UiEvent::Key(Key::Enter)), [open]);
    }

    #[test]
    fn an_open_world_offers_closing() {
        let mut m = menu(Some("192.168.1.20:28080"));
        assert!(!m.typing());
        assert_eq!(m.event(&UiEvent::Key(Key::Enter)), [UiAction::LanClose]);
        m.event(&UiEvent::Key(Key::Escape));
        assert_eq!(m.page, Page::Main);
    }

    #[test]
    fn the_entry_only_shows_for_a_hosted_world() {
        let mut m = menu(None);
        assert!(m.flat_main_keys().contains(&"ui.menu.lan"));
        m.set_lan(None);
        assert!(!m.flat_main_keys().contains(&"ui.menu.lan"));
    }
}
