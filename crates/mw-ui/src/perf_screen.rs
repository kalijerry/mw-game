//! 性能测试页：开始、进度、结果三种样子。
//!
//! 这里只画和认点击；测试本身由宿主跑，宿主把当前状态放进 [`PerfScreen::view`]。

mod draw;
mod table_draw;

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

/// 结果表的一行。
#[derive(Clone, Debug, PartialEq)]
pub struct PerfRow {
    /// 画面设置的名字。
    pub label: String,
    /// 各尺寸下的数字，和表头一一对应。
    pub values: Vec<String>,
}

/// 页面当前的样子。
#[derive(Clone, Debug, PartialEq)]
pub enum PerfView {
    /// 还没开始。
    Ready,
    Running {
        /// 0 到 1；还在准备测试世界时为 0。
        done: f32,
        /// 进度条下面的一句话：已用时间和预计剩余。
        status: String,
    },
    Done {
        /// 显卡名。
        adapter: String,
        /// 表头：各画面尺寸。
        columns: Vec<String>,
        rows: Vec<PerfRow>,
    },
    Failed(String),
}

/// 玩家点了什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerfAction {
    Quick,
    Full,
    /// 用玩家当前画面设置，关、开遮挡剔除各测一遍。
    Occlusion,
    Cancel,
    OpenFolder,
    Back,
}

const WIDTH: f32 = 580.0;
pub(super) const LINE: f32 = 18.0;
const BUTTON_H: f32 = 32.0;
pub(super) const HEAD: f32 = 38.0;

/// 性能测试页。
#[derive(Debug)]
pub struct PerfScreen {
    pub view: PerfView,
    pub(super) pointer: (f32, f32),
    pub(super) focus: Option<usize>,
    sounds: Vec<UiSound>,
}

impl Default for PerfScreen {
    fn default() -> Self {
        Self {
            view: PerfView::Ready,
            pointer: (-1.0, -1.0),
            focus: None,
            sounds: Vec::new(),
        }
    }
}

impl PerfScreen {
    /// 取出并清空待播放的性能测试页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    fn sound_for(action: PerfAction) -> UiSound {
        match action {
            PerfAction::Cancel | PerfAction::Back => UiSound::Back,
            PerfAction::Quick
            | PerfAction::Full
            | PerfAction::Occlusion
            | PerfAction::OpenFolder => UiSound::Click,
        }
    }

    pub(super) fn buttons(&self) -> &'static [(PerfAction, &'static str)] {
        use PerfAction::*;
        match self.view {
            PerfView::Ready => &[
                (Quick, "ui.perf.quick"),
                (Full, "ui.perf.full"),
                (Occlusion, "ui.perf.occlusion"),
                (Back, "ui.perf.back"),
            ],
            PerfView::Running { .. } => &[(Cancel, "ui.perf.cancel")],
            PerfView::Done { .. } | PerfView::Failed(_) => {
                &[(OpenFolder, "ui.perf.folder"), (Back, "ui.perf.back")]
            }
        }
    }

    fn body_height(&self) -> f32 {
        match &self.view {
            PerfView::Ready => LINE + 4.0 + 48.0 + 8.0 + 2.0 * LINE,
            PerfView::Running { .. } => 3.0 * LINE + 12.0,
            PerfView::Done { rows, .. } => (rows.len() + 3) as f32 * LINE + 4.0,
            PerfView::Failed(why) => (why.lines().count() + 1) as f32 * LINE + 4.0,
        }
    }

    pub(super) fn panel_rect(&self, size: (f32, f32)) -> Rect {
        let w = WIDTH.min((size.0 - 16.0).max(200.0));
        let h = (HEAD + self.body_height() + BUTTON_H + 3.0 * PAD).min(size.1.max(160.0));
        Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn button_rect(&self, size: (f32, f32), i: usize) -> Rect {
        let p = self.panel_rect(size);
        let n = self.buttons().len() as f32;
        let w = (p.w - PAD * (n + 1.0)) / n;
        Rect::new(
            p.x + PAD + i as f32 * (w + PAD),
            p.bottom() - BUTTON_H - PAD,
            w,
            BUTTON_H,
        )
    }

    /// 处理一次输入。
    pub fn event(&mut self, size: (f32, f32), ev: &UiEvent) -> Option<PerfAction> {
        let count = self.buttons().len();
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
                None
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let hit = (0..count).find(|&i| {
                    self.button_rect(size, i)
                        .contains(self.pointer.0, self.pointer.1)
                })?;
                self.focus = None;
                let action = self.buttons()[hit].0;
                self.sounds.push(Self::sound_for(action));
                Some(action)
            }
            UiEvent::Key(Key::Escape) => {
                let action = match self.view {
                    PerfView::Running { .. } => PerfAction::Cancel,
                    _ => PerfAction::Back,
                };
                self.sounds.push(Self::sound_for(action));
                Some(action)
            }
            UiEvent::Key(Key::Left | Key::Up) => {
                self.focus = Some(self.focus.map_or(0, |i| (i + count - 1) % count));
                None
            }
            UiEvent::Key(Key::Right | Key::Down | Key::Tab) => {
                self.focus = Some(self.focus.map_or(0, |i| (i + 1) % count));
                None
            }
            UiEvent::Key(Key::Enter) => {
                let i = self.focus.take()?;
                let action = self.buttons().get(i).map(|b| b.0)?;
                self.sounds.push(Self::sound_for(action));
                Some(action)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
