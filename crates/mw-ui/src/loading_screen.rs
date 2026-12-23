//! 世界创建与加载页：纯状态管理、输入事件与取消动作分发；绘制实现见 `loading_screen/draw.rs`。

mod draw;
mod state;

pub use state::{LoadingKind, LoadingPhase, LoadingProgress, LoadingState, MAX_LOADING_FRACTION};

use crate::anim::{Tween, VALUE_DURATION};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::pad_adapter::InputPromptMode;
use crate::theme::PAD;
use crate::ui_audio::UiSound;

pub(super) const SHEEN_WIDTH: f32 = 0.16;
const PANEL_WIDTH: f32 = 480.0;
pub(super) const LINE_H: f32 = 22.0;
pub(super) const BAR_H: f32 = 12.0;
const BUTTON_H: f32 = 32.0;
pub(super) const HEAD_H: f32 = 42.0;
pub(super) const TOTAL_STEPS: usize = 5;

/// 加载页发出的交互动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadingAction {
    Cancel,
}

/// 加载画面布局与绘制入口。
#[derive(Debug)]
pub struct LoadingScreen {
    pub state: LoadingState,
    /// 当前输入提示模式（键鼠 / 手柄）。
    pub prompt_mode: InputPromptMode,
    pub(super) smooth_frac: Tween,
    pub(super) pointer: (f32, f32),
    pub(super) focus: bool,
    sounds: Vec<UiSound>,
}

impl LoadingScreen {
    pub fn new(kind: LoadingKind, phase: LoadingPhase) -> Self {
        Self {
            state: LoadingState::new(kind, phase),
            prompt_mode: InputPromptMode::KeyboardMouse,
            smooth_frac: Tween::new(0.0, VALUE_DURATION),
            pointer: (-1.0, -1.0),
            focus: false,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空待播放的加载页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn phase_step(phase: LoadingPhase) -> usize {
        match phase {
            LoadingPhase::ScanSaves | LoadingPhase::ValidateSave | LoadingPhase::PrepareDir => 1,
            LoadingPhase::LoadPacks | LoadingPhase::RegisterBlocks => 2,
            LoadingPhase::LoadWorld | LoadingPhase::PrepareAudio => 3,
            LoadingPhase::PrepareShaders | LoadingPhase::PrepareChunks => 4,
            LoadingPhase::Finishing => 5,
        }
    }

    pub(super) fn panel_rect(&self, size: (f32, f32)) -> Rect {
        let w = PANEL_WIDTH.min((size.0 - 20.0).max(220.0));
        let detail_h = if self.state.detail.is_some() {
            LINE_H
        } else {
            0.0
        };
        let h = HEAD_H + 20.0 + LINE_H + BAR_H + detail_h + BUTTON_H + PAD * 4.5;
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn button_rect(&self, size: (f32, f32)) -> Rect {
        let p = self.panel_rect(size);
        let w = 148.0f32.min(p.w - 2.0 * PAD);
        Rect::new(
            p.x + ((p.w - w) / 2.0).floor(),
            p.bottom() - BUTTON_H - PAD,
            w,
            BUTTON_H,
        )
    }

    /// 处理一次界面输入。点击取消按钮、焦点回车或按 Esc 均请求取消。
    pub fn event(&mut self, size: (f32, f32), ev: &UiEvent) -> Option<LoadingAction> {
        match *ev {
            UiEvent::Tick { dt } => {
                if let Some(target) = self.state.displayed_fraction() {
                    self.smooth_frac.set_target(target);
                    self.smooth_frac.step(dt, false);
                } else {
                    self.smooth_frac.snap(0.0);
                }
                None
            }
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = false;
                None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let hit = self
                    .button_rect(size)
                    .contains(self.pointer.0, self.pointer.1);
                if hit {
                    self.sounds.push(UiSound::Back);
                }
                hit.then_some(LoadingAction::Cancel)
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                Some(LoadingAction::Cancel)
            }
            UiEvent::Key(Key::Tab | Key::Down | Key::Up | Key::Left | Key::Right) => {
                self.focus = true;
                None
            }
            UiEvent::Key(Key::Enter) if self.focus => {
                self.sounds.push(UiSound::Back);
                Some(LoadingAction::Cancel)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
