//! 聊天与指令输入框的未发送草稿槽位（与历史翻页草稿相互独立）。

use crate::input::InputLine;

/// 本次打开编辑对应的草稿槽位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DraftSlot {
    Chat,
    Command,
}

/// 分别保存未发送的普通聊天草稿与斜杠指令草稿。
#[derive(Default)]
pub(crate) struct Drafts {
    chat: String,
    cmd: String,
    slot: Option<DraftSlot>,
}

impl Drafts {
    pub(crate) fn clear_slot(&mut self) {
        self.slot = None;
    }

    pub(crate) fn as_pair(&self) -> (&str, &str) {
        (&self.chat, &self.cmd)
    }

    pub(crate) fn clear_chat(&mut self) {
        self.chat.clear();
        self.slot = None;
    }

    pub(crate) fn clear_cmd(&mut self) {
        self.cmd.clear();
        self.slot = None;
    }

    /// 打开输入框并按预填策略恢复对应草稿（`""` 对应 T，`"/"` 对应 `/`）。
    pub(crate) fn restore(&mut self, line: &mut InputLine, prefill: &str) {
        if prefill.is_empty() {
            if !self.chat.is_empty() {
                line.set(&self.chat);
                self.slot = Some(DraftSlot::Chat);
            } else if !self.cmd.is_empty() {
                line.set(&self.cmd);
                self.slot = Some(DraftSlot::Command);
            } else {
                self.slot = Some(DraftSlot::Chat);
            }
        } else if prefill == "/" {
            if !self.cmd.is_empty() {
                line.set(&self.cmd);
            } else {
                line.insert("/");
            }
            self.slot = Some(DraftSlot::Command);
        } else {
            self.slot = None;
            line.insert(prefill);
        }
    }

    /// 关闭输入框时按当前行内容保存或清空草稿。
    pub(crate) fn save_on_close(&mut self, text: String) {
        if text.is_empty() || text == "/" {
            match self.slot {
                Some(DraftSlot::Chat) => self.chat.clear(),
                Some(DraftSlot::Command) => self.cmd.clear(),
                None => {}
            }
        } else if text.starts_with('/') {
            self.cmd = text;
        } else {
            self.chat = text;
        }
        self.slot = None;
    }
}
