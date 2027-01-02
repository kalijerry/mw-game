//! 设置页“光影”页签：先选渲染器，再只列它支持的选项；图形接口收在最后的“高级”。

use super::picture::{Pic, Sub};
use super::{Cell, Entry, Outcome, Pending, SettingsPage};
use crate::draw::Rect;
use crate::i18n::{tr, tr_args};
use crate::settings::{Field, Renderer, RendererState, Settings};
use crate::ui_audio::UiSound;

/// 这一页签的下标。
pub(super) const TAB: usize = 1;
/// 渲染器卡片一行的高度，含行距。
pub(super) const CARD_H: f32 = 108.0;
const RESTART_W: f32 = 112.0;

/// 按页面上的先后。本机没有或当前渲染器不支持的由 [`visible`] 去掉。
pub(super) const LIGHTING: &[Cell] = &[
    Cell::Renderer(Renderer::Builtin),
    Cell::Renderer(Renderer::Pipeline),
    Cell::Renderer(Renderer::Metal),
    Cell::Restart(Pending::Renderer),
    Cell::FixedLook,
    Cell::Field(Field::Shaders),
    Cell::ShaderPacks,
    Cell::Pic(Pic::Open(Sub::Quality)),
    Cell::Pic(Pic::Open(Sub::Lens)),
    Cell::Pic(Pic::Open(Sub::Cinema)),
    Cell::Field(Field::Glow),
    Cell::Field(Field::GlobalLight),
    Cell::Field(Field::DepthBlur),
    Cell::Field(Field::ImprovedFog),
    #[cfg(target_os = "windows")]
    Cell::Field(Field::GraphicsBackend),
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    Cell::Field(Field::LampRayQuery),
    Cell::Restart(Pending::Device),
];

/// 这个控件现在要不要列出来。
pub(super) fn visible(cell: Cell, s: &Settings) -> bool {
    let shown = s.shown_renderer();
    match cell {
        // 只有一套可用时没什么可选。
        Cell::Renderer(r) => Renderer::CHOICES.len() > 1 && Renderer::CHOICES.contains(&r),
        Cell::Restart(Pending::Renderer) => s.renderer_pending(),
        Cell::Restart(Pending::Device) => s.device_pending(),
        Cell::FixedLook => {
            !shown.supports(Field::Shaders) && s.running_renderer() != Some(Renderer::Pipeline)
        }
        Cell::ShaderPacks => {
            shown == Renderer::Builtin || s.running_renderer() == Some(Renderer::Pipeline)
        }
        Cell::Pic(Pic::Open(Sub::Quality | Sub::Lens | Sub::Cinema)) => shown == Renderer::Builtin,
        Cell::Field(f) => shown.supports(f),
        _ => true,
    }
}

/// 本页的分组标题。子页也开在这个页签下。
pub(super) fn header(entry: &Entry, prev: Option<&Entry>) -> Option<&'static str> {
    let Entry::Cell(cell) = entry else {
        return None;
    };
    match cell {
        Cell::Pic(pic) => pic.header(),
        Cell::Renderer(_) if prev.is_none() => Some("settings.group.renderer"),
        Cell::FixedLook | Cell::Field(Field::Shaders) => Some("settings.group.shading"),
        Cell::Field(Field::GraphicsBackend) => Some("settings.group.advanced"),
        Cell::Field(Field::LampRayQuery)
            if prev != Some(&Entry::Cell(Cell::Field(Field::GraphicsBackend))) =>
        {
            Some("settings.group.advanced")
        }
        _ => None,
    }
}

/// 底部说明栏的文字。
pub(super) fn describe(cell: Cell, s: &Settings) -> String {
    match cell {
        Cell::Renderer(r) => match state_key(s.renderer_state(r)) {
            Some(state) => tr(&format!("{state}.desc")),
            None => tr("settings.renderer.desc"),
        },
        Cell::Restart(_) => tr("settings.restart.desc"),
        _ => note(s),
    }
}

/// 画质固定的渲染器，用这句话代替画质选项。
pub(super) fn note(s: &Settings) -> String {
    tr_args(
        "settings.renderer.fixed",
        &[("name", &s.shown_renderer().name())],
    )
}

pub(super) const fn state_key(state: RendererState) -> Option<&'static str> {
    match state {
        RendererState::InUse => Some("settings.renderer.state.in_use"),
        RendererState::NextStart => Some("settings.renderer.state.next_start"),
        RendererState::Failed => Some("settings.renderer.state.failed"),
        RendererState::Overridden => Some("settings.renderer.state.overridden"),
        RendererState::Idle => None,
    }
}

/// 重启提示行里的按钮。
pub(super) fn restart_button(row: Rect) -> Rect {
    Rect::new(
        row.right() - RESTART_W - 5.0,
        row.y + 5.0,
        RESTART_W,
        row.h - 10.0,
    )
}

impl SettingsPage {
    pub(super) fn pick_renderer(&mut self, r: Renderer, s: &mut Settings) -> Outcome {
        if !s.select_renderer(r) {
            return Outcome::None;
        }
        self.sounds.push(UiSound::Tab);
        Outcome::Changed
    }
}
