//! 制图台专用界面：查看地图比例/锁定状态与地标数，并用纸张放大、空白地图复制分身、玻璃板锁定。

mod draw;

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::PAD;
use crate::ui_audio::UiSound;

/// 制图台界面提交给宿主的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartographyCmd {
    /// 消耗纸张将当前地图放大一档（1:1 → … → 1:16）。
    ScaleUp,
    /// 消耗空白地图复制一份共享同一编号（动态更新）的分身。
    Clone,
    /// 消耗玻璃板生成永久冻结的锁定地图副本。
    Lock,
}

/// 制图台当前可见状态快照（由宿主填充）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CartographyView {
    /// 当前放入的地图编号；`None` 表示尚未放入编号地图。
    pub map_id: Option<u64>,
    /// 当前比例档位（0..=4 对应 1:1..=1:16）。
    pub scale: u8,
    /// 是否已被玻璃板锁定。
    pub locked: bool,
    /// 地图上已钉下的旗帜地标数。
    pub banner_count: usize,
    /// 已探索像素数量（0..=16384）。
    pub explored_pixels: usize,
    /// 背包中是否持有纸张。
    pub has_paper: bool,
    /// 背包中是否持有空白地图。
    pub has_empty_map: bool,
    /// 背包中是否持有玻璃板。
    pub has_glass_pane: bool,
}

impl CartographyView {
    /// 当前地图是否允许放大（有图、未锁、未到 1:16 且有纸张）。
    pub fn can_scale_up(&self) -> bool {
        self.map_id.is_some() && !self.locked && self.scale < 4 && self.has_paper
    }

    /// 当前地图是否允许复制（有图且有空白地图）。
    pub fn can_clone(&self) -> bool {
        self.map_id.is_some() && self.has_empty_map
    }

    /// 当前地图是否允许锁定（有图、未锁且有玻璃板）。
    pub fn can_lock(&self) -> bool {
        self.map_id.is_some() && !self.locked && self.has_glass_pane
    }

    /// 比例文本（`1:1` .. `1:16`）。
    pub fn scale_text(&self) -> String {
        format!("1:{}", 1_u32 << self.scale.min(4))
    }

    /// 放大后的比例文本；已满级时返回 `None`。
    pub fn next_scale_text(&self) -> Option<String> {
        (self.scale < 4).then(|| format!("1:{}", 1_u32 << (self.scale + 1)))
    }
}

const PANEL_W: f32 = 340.0;
const PANEL_H: f32 = 248.0;
const BTN_H: f32 = 28.0;
const BTN_GAP: f32 = 6.0;

/// 制图台窗口状态与输入分发。
pub struct CartographyScreen {
    pub view: CartographyView,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    selected: usize,
    sounds: Vec<UiSound>,
}

impl CartographyScreen {
    /// 在逻辑屏幕尺寸 `size` 内居中创建制图台窗口。
    pub fn new(size: (f32, f32), view: CartographyView) -> Self {
        let rect = Rect::new(
            ((size.0 - PANEL_W) * 0.5).floor().max(0.0),
            ((size.1 - PANEL_H) * 0.5).floor().max(0.0),
            PANEL_W,
            PANEL_H,
        );
        Self {
            view,
            rect,
            size,
            pointer: (0.0, 0.0),
            selected: 0,
            sounds: Vec::new(),
        }
    }

    /// 用宿主最新快照刷新显示。
    pub fn set_view(&mut self, view: CartographyView) {
        self.view = view;
    }

    /// 取出并清空待播放界面音效。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn preview_card(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 32.0,
            self.rect.w - 2.0 * PAD,
            78.0,
        )
    }

    pub(super) fn op_buttons(&self) -> [Rect; 3] {
        let x = self.rect.x + PAD;
        let w = self.rect.w - 2.0 * PAD;
        let y0 = self.preview_card().bottom() + 10.0;
        [
            Rect::new(x, y0, w, BTN_H),
            Rect::new(x, y0 + BTN_H + BTN_GAP, w, BTN_H),
            Rect::new(x, y0 + (BTN_H + BTN_GAP) * 2.0, w, BTN_H),
        ]
    }

    pub(super) fn close_button(&self) -> Rect {
        let w = 96.0;
        Rect::new(
            self.rect.right() - PAD - w,
            self.rect.bottom() - PAD - 24.0,
            w,
            24.0,
        )
    }

    fn trigger(&mut self, index: usize) -> Vec<UiAction> {
        let (cmd, enabled) = match index {
            0 => (CartographyCmd::ScaleUp, self.view.can_scale_up()),
            1 => (CartographyCmd::Clone, self.view.can_clone()),
            _ => (CartographyCmd::Lock, self.view.can_lock()),
        };
        if !enabled {
            self.sounds.push(UiSound::Denied);
            return Vec::new();
        }
        self.selected = index;
        self.sounds.push(UiSound::Click);
        vec![UiAction::Cartography(cmd)]
    }

    /// 分发按键和指针事件。
    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::Closed]
            }
            UiEvent::Char('1') => self.trigger(0),
            UiEvent::Char('2') => self.trigger(1),
            UiEvent::Char('3') => self.trigger(2),
            UiEvent::Key(Key::Up) => {
                self.selected = self.selected.saturating_sub(1);
                self.sounds.push(UiSound::Tick);
                Vec::new()
            }
            UiEvent::Key(Key::Down) => {
                self.selected = (self.selected + 1).min(2);
                self.sounds.push(UiSound::Tick);
                Vec::new()
            }
            UiEvent::Key(Key::Enter) => self.trigger(self.selected),
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                Vec::new()
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let btns = self.op_buttons();
                for (i, r) in btns.iter().enumerate() {
                    if r.contains(x, y) {
                        return self.trigger(i);
                    }
                }
                if self.close_button().contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return vec![UiAction::Closed];
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
