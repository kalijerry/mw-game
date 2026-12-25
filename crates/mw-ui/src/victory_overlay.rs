//! 通用通关结算浮层：参数化展示底座主线、工业跃迁门或扩展玩法包的通关结果。
//!
//! 本组件只持有纯展示数据，不依赖任何玩法规则包；点击或键盘确认后向宿主返回
//! [`VictoryAction`]，由宿主负责打开致谢页、继续游玩或返回主菜单（保留存档）。

use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

mod draw;
#[cfg(test)]
mod tests;

/// 通关路线标识，供统计、文案与样式区分。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VictoryTrack {
    /// 底座四幕主线。
    BaseMainline,
    /// 工业终局主线（跃迁门）。
    FactoryWarpGate,
    /// 其他可选玩法包路线，携稳定键（如 `"magic"`、`"farm"`）。
    Pack(&'static str),
}

impl VictoryTrack {
    /// 路线徽标对应的默认语言键。
    pub(super) fn badge_key(self) -> &'static str {
        match self {
            VictoryTrack::BaseMainline => "ui.victory.track.base_mainline",
            VictoryTrack::FactoryWarpGate => "ui.victory.track.factory_warp_gate",
            VictoryTrack::Pack(_) => "ui.victory.track.pack",
        }
    }
}

/// 结算界面的一条关键指标（如“用时”“完成勋章”）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VictoryStat {
    /// 指标标签（已本地化文本）。
    pub label: String,
    /// 指标数值（已本地化文本）。
    pub value: String,
}

/// 结算界面展示数据（纯数据，不依赖任何玩法规则包）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VictorySummary {
    /// 通关路线。
    pub track: VictoryTrack,
    /// 主标题（已本地化文本）。
    pub title: String,
    /// 摘要正文（已本地化文本）。
    pub summary: String,
    /// 关键统计行。
    pub stats: Vec<VictoryStat>,
    /// 致谢按钮文案（默认走 `ui.title.credits`）。
    pub credits_label: Option<String>,
    /// 继续游玩按钮文案（默认走 `ui.victory.continue`）。
    pub continue_label: Option<String>,
    /// 返回主菜单按钮文案（默认走 `ui.victory.return_title`）。
    pub return_label: Option<String>,
}

/// 用户在通关结算浮层上的操作结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VictoryAction {
    /// 打开致谢与开源许可页。
    OpenCredits,
    /// 关闭浮层并继续当前存档游玩。
    ContinuePlay,
    /// 返回主菜单（保留存档）。
    ReturnTitle,
}

/// 三个底部操作按钮的固定顺序。
pub(super) const ACTIONS: [VictoryAction; 3] = [
    VictoryAction::OpenCredits,
    VictoryAction::ContinuePlay,
    VictoryAction::ReturnTitle,
];

/// 可复用的通关结算浮层组件（无渲染器依赖，输出 `DrawList`）。
pub struct VictoryOverlay {
    size: (f32, f32),
    data: VictorySummary,
    pointer: (f32, f32),
    focus: Option<usize>,
    sounds: Vec<UiSound>,
}

impl VictoryOverlay {
    /// 使用视口尺寸与结算数据创建浮层。
    pub fn new(size: (f32, f32), data: VictorySummary) -> Self {
        Self {
            size,
            data,
            pointer: (0.0, 0.0),
            focus: Some(1),
            sounds: Vec::new(),
        }
    }

    /// 更新视口尺寸。
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// 只读访问当前结算数据。
    pub fn data(&self) -> &VictorySummary {
        &self.data
    }

    /// 取走积攒的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(240.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 32.0).clamp(260.0, 560.0).min(max_w);
        let stat_h = (self.data.stats.len() as f32) * 24.0;
        let h = (200.0 + stat_h).clamp(220.0, 440.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn button_rects(&self) -> [Rect; 3] {
        let p = self.panel_rect();
        let gap = 8.0;
        let inner = (p.w - 2.0 * PAD - gap * 2.0).max(180.0);
        let bw = (inner / 3.0).floor();
        let bh = 32.0;
        let y = p.bottom() - PAD - bh;
        [
            Rect::new(p.x + PAD, y, bw, bh),
            Rect::new(p.x + PAD + bw + gap, y, bw, bh),
            Rect::new(
                p.x + PAD + (bw + gap) * 2.0,
                y,
                p.w - 2.0 * PAD - (bw + gap) * 2.0,
                bh,
            ),
        ]
    }

    fn shift_focus(&mut self, delta: isize) {
        let cur = self.focus.unwrap_or(1) as isize;
        let next = (cur + delta).rem_euclid(ACTIONS.len() as isize) as usize;
        self.focus = Some(next);
        self.sounds.push(UiSound::Tab);
    }

    /// 处理输入事件；命中按钮、`Enter` 或 `Escape` 时返回对应动作。
    pub fn event(&mut self, ev: &UiEvent) -> Option<VictoryAction> {
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
                None
            }
            UiEvent::Key(Key::Left) => {
                self.shift_focus(-1);
                None
            }
            UiEvent::Key(Key::Right | Key::Tab) => {
                self.shift_focus(1);
                None
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                Some(VictoryAction::ContinuePlay)
            }
            UiEvent::Key(Key::Enter) => {
                let idx = self.focus.unwrap_or(1);
                self.sounds.push(UiSound::Click);
                Some(ACTIONS[idx])
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let rects = self.button_rects();
                for (i, rect) in rects.iter().enumerate() {
                    if rect.contains(x, y) {
                        self.sounds.push(UiSound::Click);
                        return Some(ACTIONS[i]);
                    }
                }
                None
            }
            _ => None,
        }
    }
}
