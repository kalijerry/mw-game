//! 暂停菜单与光影包子页之间的转发。

use super::{Menu, Page};
use crate::action::UiAction;
use crate::input::UiEvent;
use crate::shader_packs::{PageOutcome, ShaderPackView};

impl Menu {
    /// 接收宿主回传的光影列表、参数与待确认的操作。
    pub fn update_shader_packs(&mut self, update: crate::shader_packs::EditorUpdate) {
        self.shader_packs.update(update);
    }

    /// 换上宿主给的光影包内容。
    pub fn set_shader_packs(&mut self, view: ShaderPackView) {
        self.shader_packs.set_view(view);
    }

    pub(super) fn shader_pack_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
        }
        let out = self
            .shader_packs
            .event(self.size, self.pointer, ev, &mut self.settings);
        self.sounds.extend(self.shader_packs.take_sounds());
        match out {
            PageOutcome::None => vec![],
            PageOutcome::Changed => {
                vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))]
            }
            PageOutcome::Intent(intent) => vec![UiAction::ShaderPack(intent)],
            PageOutcome::Back => {
                self.page = Page::Settings;
                vec![]
            }
        }
    }
}
