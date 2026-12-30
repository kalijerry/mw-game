//! 自绘输入框的全选（Ctrl+A）。所有输入框都走同一套：
//!
//! - 画的时候，焦点输入框控件把文字长度记进 [`DrawList`]，全选中时垫一层底色；
//! - 全选后打字、粘贴或退格，先向界面补发等长的退格，再走原来的处理，
//!   所以各个窗口自己的搜索、过滤照常刷新，不用逐个改。

use std::cell::Cell;

use crate::draw::DrawList;
use crate::input::{Key, UiEvent};
use crate::press::Press;

/// 绘制列表上带着的全选信息。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct EditMark {
    /// 焦点输入框是否全选中。
    pub(crate) select_all: bool,
    /// 这一帧焦点输入框里的字数。
    pub(crate) focused_len: usize,
    /// 左键按住状态，见 [`crate::press`]。
    pub(crate) press: Press,
}

/// 一个界面根（局内 [`crate::Ui`] 或标题页）的全选状态。
#[derive(Default)]
pub(crate) struct TextSelect {
    on: bool,
    /// 顺着同一条事件流记下的左键按住状态。
    press: Press,
    /// 上一帧焦点输入框里的字数。
    len: Cell<usize>,
}

impl TextSelect {
    /// 开画前：把全选状态交给控件，清掉上一帧的字数。
    pub(crate) fn begin(&self, out: &mut DrawList) {
        out.edit = EditMark {
            select_all: self.on,
            focused_len: 0,
            press: self.press,
        };
    }

    /// 画完后记下焦点输入框的字数。
    pub(crate) fn end(&self, out: &DrawList) {
        self.len.set(out.edit.focused_len);
    }

    /// 过一遍事件。`None` 表示这个事件已经用掉；`Some(n)` 表示照常处理，
    /// 处理前要先补发 `n` 次退格。
    pub(crate) fn filter(&mut self, ev: &UiEvent) -> Option<usize> {
        self.press.track(ev);
        let key = match ev {
            UiEvent::Key(key) | UiEvent::KeyMod { key, .. } => Some(*key),
            _ => None,
        };
        if key == Some(Key::SelectAll) {
            self.on = self.len.get() > 0;
            return None;
        }
        if !self.on {
            return Some(0);
        }
        let erase = match ev {
            UiEvent::Char(_) | UiEvent::Paste(_) => self.len.get(),
            // 这次退格本身删掉最后一个。
            _ if key == Some(Key::Backspace) => self.len.get().saturating_sub(1),
            UiEvent::Press { .. } | UiEvent::PressMod { .. } => 0,
            _ if key.is_some() => 0,
            // 鼠标移动、滚轮、计时不取消选区。
            _ => return Some(0),
        };
        self.on = false;
        Some(erase)
    }
}

#[cfg(test)]
mod tests;
