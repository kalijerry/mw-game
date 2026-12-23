//! 标准模态确认框（E4 海拔）：全屏 `bg_scrim` 遮罩、顶部强调条与手柄焦点锁定。
//!
//! 危险确认（[`ModalTone::Danger`]）默认焦点落在安全取消项；绘制实现见子模块 `draw`。

mod draw;
pub use draw::{draw_modal, modal_layout};

use crate::anim::{Tween, PANEL_DURATION};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::PadButton;
use crate::tokens::Breakpoint;
use crate::ui_audio::UiSound;

/// 模态框语义强调色阶。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModalTone {
    /// 暖铜常规确认。
    #[default]
    Accent,
    /// 绯红高危确认（默认焦点置于取消按钮）。
    Danger,
}

/// 模态框内部锁定焦点位置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModalFocus {
    /// 取消按钮（左侧，安全默认）。
    #[default]
    Cancel,
    /// 确认按钮（右侧）。
    Confirm,
}

/// 模态框交互结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModalOutcome {
    /// 仍在展示，等待用户操作。
    Pending,
    /// 用户取消或按 `Esc` / 手柄返回。
    Cancelled,
    /// 用户确认执行主操作。
    Confirmed,
}

/// 模态框绘制与布局规格。
#[derive(Clone, Copy, Debug)]
pub struct ModalSpec<'a> {
    /// 标题文本。
    pub title: &'a str,
    /// 正文说明。
    pub body: &'a str,
    /// 取消按钮文案（左）。
    pub cancel_label: &'a str,
    /// 确认按钮文案（右）。
    pub confirm_label: &'a str,
    /// 顶部强调条与确认按钮语义。
    pub tone: ModalTone,
    /// 当前布局断点（`Compact` 下按钮高度 ≥ 44pt）。
    pub breakpoint: Breakpoint,
}

/// 模态框运行状态（含入场淡入/微位移通道）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModalState {
    /// 当前是否打开。
    pub open: bool,
    /// 当前锁定焦点。
    pub focus: ModalFocus,
    /// 悬停按钮。
    pub hover: Option<ModalFocus>,
    /// 入场动画通道（140ms）。
    pub anim: Tween,
}

impl Default for ModalState {
    fn default() -> Self {
        Self {
            open: false,
            focus: ModalFocus::Cancel,
            hover: None,
            anim: Tween::new(0.0, PANEL_DURATION),
        }
    }
}

impl ModalState {
    /// 打开模态框：危险态默认焦点落在取消按钮，常规态落在确认按钮。
    pub fn open(&mut self, tone: ModalTone, reduced_motion: bool) {
        self.open = true;
        self.hover = None;
        self.focus = match tone {
            ModalTone::Danger => ModalFocus::Cancel,
            ModalTone::Accent => ModalFocus::Confirm,
        };
        if reduced_motion {
            self.anim.snap(1.0);
        } else {
            self.anim.snap(0.0);
            self.anim.set_target(1.0);
        }
    }

    /// 关闭模态框。
    pub fn close(&mut self, reduced_motion: bool) {
        self.open = false;
        self.hover = None;
        if reduced_motion {
            self.anim.snap(0.0);
        } else {
            self.anim.set_target(0.0);
        }
    }

    /// 推进模态入场动画，返回是否产生视觉变化。
    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        self.anim.step(dt, reduced_motion)
    }

    /// 切换焦点到另一按钮并返回 [`UiSound::Tick`]。
    pub fn toggle_focus(&mut self) -> UiSound {
        self.focus = match self.focus {
            ModalFocus::Cancel => ModalFocus::Confirm,
            ModalFocus::Confirm => ModalFocus::Cancel,
        };
        UiSound::Tick
    }

    /// 处理锁定在模态框内的手柄按键。
    pub fn handle_pad(&mut self, btn: PadButton) -> (ModalOutcome, Option<UiSound>) {
        if !self.open {
            return (ModalOutcome::Pending, None);
        }
        match btn {
            PadButton::DpadLeft => {
                if self.focus != ModalFocus::Cancel {
                    self.focus = ModalFocus::Cancel;
                    (ModalOutcome::Pending, Some(UiSound::Tick))
                } else {
                    (ModalOutcome::Pending, None)
                }
            }
            PadButton::DpadRight => {
                if self.focus != ModalFocus::Confirm {
                    self.focus = ModalFocus::Confirm;
                    (ModalOutcome::Pending, Some(UiSound::Tick))
                } else {
                    (ModalOutcome::Pending, None)
                }
            }
            PadButton::East => {
                self.open = false;
                (ModalOutcome::Cancelled, Some(UiSound::Back))
            }
            PadButton::South => {
                self.open = false;
                match self.focus {
                    ModalFocus::Cancel => (ModalOutcome::Cancelled, Some(UiSound::Back)),
                    ModalFocus::Confirm => (ModalOutcome::Confirmed, Some(UiSound::Click)),
                }
            }
            _ => (ModalOutcome::Pending, None),
        }
    }

    /// 处理锁定在模态框内的键鼠事件（阻止事件穿透到下层窗口）。
    pub fn handle_event(
        &mut self,
        viewport: Rect,
        spec: &ModalSpec<'_>,
        pointer: (f32, f32),
        ev: &UiEvent,
    ) -> (ModalOutcome, Option<UiSound>) {
        if !self.open {
            return (ModalOutcome::Pending, None);
        }
        let (_, cancel_r, confirm_r) = modal_layout(viewport, spec.breakpoint);
        match *ev {
            UiEvent::Move { x, y } => {
                self.hover = if cancel_r.contains(x, y) {
                    Some(ModalFocus::Cancel)
                } else if confirm_r.contains(x, y) {
                    Some(ModalFocus::Confirm)
                } else {
                    None
                };
                (ModalOutcome::Pending, None)
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = pointer;
                if cancel_r.contains(x, y) {
                    self.open = false;
                    (ModalOutcome::Cancelled, Some(UiSound::Back))
                } else if confirm_r.contains(x, y) {
                    self.open = false;
                    (ModalOutcome::Confirmed, Some(UiSound::Click))
                } else {
                    (ModalOutcome::Pending, None)
                }
            }
            UiEvent::Key(Key::Escape) => {
                self.open = false;
                (ModalOutcome::Cancelled, Some(UiSound::Back))
            }
            UiEvent::Key(Key::Tab) => (ModalOutcome::Pending, Some(self.toggle_focus())),
            UiEvent::Key(Key::Left) => {
                if self.focus != ModalFocus::Cancel {
                    self.focus = ModalFocus::Cancel;
                    (ModalOutcome::Pending, Some(UiSound::Tick))
                } else {
                    (ModalOutcome::Pending, None)
                }
            }
            UiEvent::Key(Key::Right) => {
                if self.focus != ModalFocus::Confirm {
                    self.focus = ModalFocus::Confirm;
                    (ModalOutcome::Pending, Some(UiSound::Tick))
                } else {
                    (ModalOutcome::Pending, None)
                }
            }
            UiEvent::Key(Key::Enter) => {
                self.open = false;
                match self.focus {
                    ModalFocus::Cancel => (ModalOutcome::Cancelled, Some(UiSound::Back)),
                    ModalFocus::Confirm => (ModalOutcome::Confirmed, Some(UiSound::Click)),
                }
            }
            _ => (ModalOutcome::Pending, None),
        }
    }
}
