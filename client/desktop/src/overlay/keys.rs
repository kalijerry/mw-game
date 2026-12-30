//! 叠加界面的键盘：聊天输入、地图操作，以及 T、/、M、F1、F3、F6 这些快捷键。

use super::Overlay;
use mw_chat::{ChatKey, Submitted};
use mw_ui::keybinds::DebugCombo;
use winit::keyboard::KeyCode as Key;

/// 一次按键的去向。
pub enum Press {
    /// 叠加界面没用上，交给游戏。
    Pass,
    /// 局内按下 Shift 加视角键，交给宿主切换本机形象。
    CycleOutfit,
    /// 用掉了。`submitted` 是聊天框提交出来的东西，由窗口循环交给命令执行。
    Used(Option<Submitted>),
}

fn chat_key(k: Key, shift: bool) -> Option<ChatKey> {
    Some(match k {
        Key::Enter | Key::NumpadEnter => ChatKey::Enter,
        Key::Escape => ChatKey::Escape,
        Key::Backspace => ChatKey::Backspace,
        Key::Delete => ChatKey::Delete,
        Key::ArrowLeft => ChatKey::Left,
        Key::ArrowRight => ChatKey::Right,
        Key::ArrowUp => ChatKey::Up,
        Key::ArrowDown => ChatKey::Down,
        Key::Home => ChatKey::Home,
        Key::End => ChatKey::End,
        Key::Tab if shift => ChatKey::BackTab,
        Key::Tab => ChatKey::Tab,
        Key::PageUp => ChatKey::PageUp,
        Key::PageDown => ChatKey::PageDown,
        _ => return None,
    })
}

impl Overlay {
    /// 处理一次按下（含按住重复），不带 Shift 修饰键。
    #[cfg(test)]
    pub fn key(&mut self, k: Key, text: Option<&str>, repeat: bool, in_play: bool) -> Press {
        self.key_with_shift(k, text, repeat, in_play, false)
    }

    /// 处理一次按下（含按住重复）。`text` 是这次按键产生的文字，`in_play` 表示当前在游玩
    /// （鼠标已捕获、没有物品界面），`shift` 表示当前按着 Shift。
    pub fn key_with_shift(
        &mut self,
        k: Key,
        text: Option<&str>,
        repeat: bool,
        in_play: bool,
        shift: bool,
    ) -> Press {
        if self.chat.is_open() {
            return match chat_key(k, shift) {
                Some(ck) => {
                    if ck == ChatKey::Enter && super::claims::is_claim_line(&self.chat.line.text())
                    {
                        let line = self.chat.line.take();
                        let line = line.trim().to_owned();
                        self.claims.queue_remote(line);
                        self.chat.close();
                        self.swallow = true;
                        return Press::Used(None);
                    }
                    let was_open = self.chat.is_open();
                    let out = self.chat.key(ck);
                    self.swallow |= was_open && !self.chat.is_open();
                    Press::Used(out)
                }
                None => {
                    if let Some(t) = text {
                        self.chat.text(t);
                    }
                    Press::Used(None)
                }
            };
        }
        if self.victory_open() {
            return Press::Used(None);
        }
        if self.net.as_ref().is_some_and(|n| n.show_modal) {
            if !repeat {
                match k {
                    Key::ArrowLeft | Key::ArrowRight | Key::Tab => self.toggle_net_focus(),
                    Key::Enter | Key::NumpadEnter | Key::Space => {
                        *self.net_action.borrow_mut() = Some(self.confirm_net_focus());
                    }
                    _ => {}
                }
            }
            return Press::Used(None);
        }
        if self.social_open() {
            if k == Key::Escape && !repeat {
                self.close_social();
                self.swallow = true;
            }
            return Press::Used(None);
        }
        if self.realm_relink.is_open() {
            if k == Key::Escape && !repeat {
                self.close_realm_relink();
                self.swallow = true;
            }
            return Press::Used(None);
        }
        if self.wp_ui.is_open() {
            if self.wp_ui_typing() {
                if k == Key::Escape && !repeat {
                    self.wp_ui_back();
                    self.swallow = true;
                }
            } else if !repeat {
                match k {
                    Key::Escape | Key::KeyU => {
                        self.wp_ui_back();
                        self.swallow = true;
                    }
                    Key::KeyB => {
                        self.wp_ui.pending = Some(if self.map.open {
                            super::wp_ui::WpPending::CreateAtMapCenter
                        } else {
                            super::wp_ui::WpPending::CreateAtPlayer
                        });
                    }
                    Key::Semicolon => self.cycle_waypoint_group(shift),
                    _ => {}
                }
            }
            return Press::Used(None);
        }
        if self.map.open {
            if self.map_menu_typing() {
                if k == Key::Escape && !repeat {
                    self.map_menu_back();
                }
            } else if k == Key::Escape && !repeat && self.map_menu_back() {
                self.swallow = true;
            } else if !repeat {
                match k {
                    Key::KeyM | Key::Escape => {
                        self.map.open = false;
                        self.swallow = true;
                    }
                    Key::KeyB => {
                        self.wp_ui.pending = Some(super::wp_ui::WpPending::CreateAtMapCenter);
                    }
                    Key::KeyU => self.open_waypoint_list(),
                    Key::Semicolon => self.cycle_waypoint_group(shift),
                    _ => {}
                }
            }
            return Press::Used(None);
        }
        if !in_play || repeat {
            return Press::Pass;
        }
        match k {
            Key::KeyT => self.chat.open_with_draft(""),
            Key::Slash | Key::NumpadDivide => self.chat.open_with_draft("/"),
            Key::KeyM => self.map.open_at_player(),
            Key::KeyB => self.wp_ui.pending = Some(super::wp_ui::WpPending::CreateAtPlayer),
            Key::KeyU => self.open_waypoint_list(),
            Key::Semicolon => self.cycle_waypoint_group(shift),
            Key::KeyZ => self.mini.enlarged = true,
            Key::KeyI => self.mini.zoom(-1),
            Key::KeyO => self.mini.zoom(1),
            Key::KeyY => self.info.wants_settings = true,
            Key::F1 => self.shown = !self.shown,
            Key::F3 => {
                self.f3_down = true;
                self.f3_combo = false;
            }
            Key::F5 if shift => return Press::CycleOutfit,
            Key::F5 => self.view = self.view.next(),
            Key::F6 => self.probe_panel = !self.probe_panel,
            Key::Tab if self.net.is_some() => self.show_players = true,
            _ if text == Some("/") => self.chat.open_with_draft("/"),
            _ => return Press::Pass,
        }
        Press::Used(None)
    }

    /// F3 是否正按着。
    pub(crate) fn f3_held(&self) -> bool {
        self.f3_down
    }

    /// 执行一个 F3 组合；用过组合后松开 F3 不再开关调试面板。
    pub(crate) fn debug_combo(&mut self, combo: DebugCombo) {
        use DebugCombo as D;
        // 联机进别人的服时时间停不住；本机宿主跟着停。
        let can_hold = self.net.is_none() || self.time_hold.hosted;
        match combo {
            D::ChunkBorders => self.show_chunks = !self.show_chunks,
            D::Hitbox => self.show_hitbox = !self.show_hitbox,
            D::Centers => self.show_centers = !self.show_centers,
            D::GpuExport => self.gpu_export.request(),
            D::GlobalLight => crate::global_light::flip(),
            D::Pin => self.pin.toggle(),
            D::PeekNext => self.peek.step(1),
            D::PeekPrev => self.peek.step(-1),
            D::GenLock => self.gen_test.next_lock(),
            D::GenFlip => self.gen_test.flip(),
            D::Upscale => self.upscale_next = true,
            D::Overdraw => self.peek.overdraw(),
            D::TimeHold if can_hold => self.time_hold.toggle(),
            D::TimeStep if can_hold => self.time_hold.step(),
            D::TimeHold | D::TimeStep => return,
            D::Brief => self.debug_brief = !self.debug_brief,
            D::Sample => {
                let (kind, text) = self.sampling.toggle();
                self.say(kind, text);
            }
        }
        self.f3_combo = true;
    }

    /// 松开一个键。F3 单独按一下在松开时开关调试面板，按着 F3 用过组合键则不开关；Tab 松开收起玩家列表，放大键松开缩回小地图。
    pub fn key_up(&mut self, k: Key) {
        if k == Key::KeyZ {
            self.mini.enlarged = false;
        }
        if k == Key::Tab {
            self.show_players = false;
        }
        if k == Key::F3 && std::mem::take(&mut self.f3_down) && !self.f3_combo {
            self.debug = !self.debug;
        }
    }

    /// 输入法提交的文字。
    pub fn commit(&mut self, text: &str) {
        self.chat.text(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_tab_maps_to_back_tab() {
        assert_eq!(chat_key(Key::Tab, false), Some(ChatKey::Tab));
        assert_eq!(chat_key(Key::Tab, true), Some(ChatKey::BackTab));
    }

    #[test]
    fn changing_outfit_consumes_one_play_press_without_moving_the_camera() {
        let mut o = Overlay::new(None);
        let view = o.view;
        let change = |o: &mut Overlay, repeat, playing| {
            matches!(
                o.key_with_shift(Key::F5, None, repeat, playing, true),
                Press::CycleOutfit
            )
        };
        assert!(change(&mut o, false, true));
        assert!(!change(&mut o, true, true));
        assert!(!change(&mut o, false, false));
        o.map.open = true;
        assert!(!change(&mut o, false, true));
        o.map.open = false;
        o.chat.open("");
        assert!(!change(&mut o, false, true));
        assert_eq!(o.view, view);
    }

    #[test]
    fn overlay_key_with_shift_cycles_chat_backwards() {
        let mut o = Overlay::new(None);
        o.chat.open("/t");
        assert!(matches!(
            o.key(Key::Tab, None, false, true),
            Press::Used(None)
        ));
        assert_eq!(o.chat.line.text(), "/teammsg");
        assert!(matches!(
            o.key_with_shift(Key::Tab, None, false, true, true),
            Press::Used(None)
        ));
        assert_eq!(o.chat.line.text(), "/tp");
    }
}
