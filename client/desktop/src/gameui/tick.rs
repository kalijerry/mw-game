//! `GameUi` 的客户端纯视觉帧时钟与全局 `egui` 主题桥同步。

use crate::overlay::theme_bridge::apply_egui_theme;
use mw_ui::skin::Look;
use mw_ui::{clamp_dt, Key, UiEvent};
use mw_uipaint::{GuiSkin, Translator};
use std::time::Instant;

/// 没有界面打开时仍允许透传给 `mw-ui` 的事件（快捷键与纯视觉 Tick）。
pub(super) fn allowed_in_hud(ev: &UiEvent) -> bool {
    matches!(ev, UiEvent::Tick { .. })
        || matches!(
            ev.key_info().map(|(k, _)| k),
            Some(Key::Escape | Key::Inventory | Key::Recipes | Key::SwapHands)
        )
}

/// 维护帧间 `dt` 与已同步的全局 `egui::Visuals` 主题外观。
#[derive(Default)]
pub(super) struct UiBridge {
    last_tick: Option<Instant>,
    applied_look: Option<Look>,
    applied_skin_rev: u64,
}

impl UiBridge {
    /// 生成本帧夹紧后的纯视觉 `UiEvent::Tick { dt }`（首帧 `dt = 0.0`）。
    pub(super) fn next_tick(&mut self) -> UiEvent {
        let now = Instant::now();
        let dt = self.last_tick.map_or(0.0, |prev| {
            clamp_dt(now.saturating_duration_since(prev).as_secs_f32())
        });
        self.last_tick = Some(now);
        UiEvent::Tick { dt }
    }

    /// 合并本帧纯视觉 Tick、键鼠翻译事件与外部（手柄）事件。
    pub(super) fn events(
        &mut self,
        translator: &mut Translator,
        raw: &[egui::Event],
        time: f64,
        typing: bool,
        extra: Vec<UiEvent>,
    ) -> impl Iterator<Item = UiEvent> {
        std::iter::once(self.next_tick())
            .chain(translator.translate(raw, time, typing))
            .chain(extra)
    }

    /// 外观或材质包皮肤修订号变化时无条件同步全局 `egui::Visuals`。
    pub(super) fn sync(&mut self, ctx: &egui::Context, look: Look, skin: Option<&GuiSkin>) {
        let rev = skin.map_or(0, GuiSkin::revision);
        if self.applied_look != Some(look) || self.applied_skin_rev != rev {
            apply_egui_theme(ctx, look, skin);
            self.applied_look = Some(look);
            self.applied_skin_rev = rev;
        }
    }
}
