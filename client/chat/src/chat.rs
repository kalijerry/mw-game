//! 聊天框状态：开关、输入行、记录和提交。

use crate::command::Command;
use crate::complete::{hints, Hint, Names};
use crate::input::InputLine;
use crate::log::{ChatLog, Kind};
use crate::parse::parse;

/// 调用方把平台按键翻译成这些抽象按键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatKey {
    Enter,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Tab,
    /// Shift+Tab 反向循环补全候选。
    BackTab,
    PageUp,
    PageDown,
}

/// 提交一行的结果。
#[derive(Clone, Debug, PartialEq)]
pub enum Submitted {
    Say(String),
    Command(Command),
    /// 命令写错了，文字可直接显示。
    Invalid(String),
}

/// 当前 Tab 补全的候选、选中位置与光标后的保留文本。
struct Cycle {
    list: Vec<Hint>,
    at: Option<usize>,
    after: String,
}

#[derive(Default)]
pub struct Chat {
    pub log: ChatLog,
    pub line: InputLine,
    open: bool,
    /// 聊天框里向上滚过的条数。
    scroll: usize,
    /// 当前 Tab 补全状态。
    cycle: Option<Cycle>,
    /// 为真时补全不列出需要作弊权限的命令。默认不限制。
    pub restrict_privileged: bool,
    /// 补全用的物品和方块名。
    pub names: Names,
    /// 未发送的聊天与指令草稿槽位。
    drafts: crate::draft::Drafts,
}

impl Chat {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    /// 打开聊天框。按 `/` 打开时带上斜杠。
    pub fn open(&mut self, prefill: &str) {
        self.open = true;
        self.scroll = 0;
        self.cycle = None;
        self.drafts.clear_slot();
        self.line.clear();
        self.line.insert(prefill);
    }

    /// 打开聊天框并在空预填（`T`）或 `/` 预填时恢复未发送的草稿，光标置于末尾。
    pub fn open_with_draft(&mut self, prefill: &str) {
        self.open = true;
        self.scroll = 0;
        self.cycle = None;
        self.line.clear();
        self.drafts.restore(&mut self.line, prefill);
    }

    /// 当前保存的聊天草稿与指令草稿（供界面提示与测试读取）。
    pub fn drafts(&self) -> (&str, &str) {
        self.drafts.as_pair()
    }

    /// 关闭聊天框；未发送的非空输入自动保留为草稿，清空后关闭则清除对应槽位草稿。
    pub fn close(&mut self) {
        if self.open {
            self.drafts.save_on_close(self.line.text());
        }
        self.open = false;
        self.line.clear();
        self.cycle = None;
    }

    /// 输入文字（来自键盘文本事件）。
    pub fn text(&mut self, s: &str) {
        if self.open {
            self.line.insert(s);
            self.cycle = None;
        }
    }

    pub fn say(&mut self, kind: Kind, text: impl Into<String>, now: f64) {
        self.log.push(kind, text, now);
    }

    /// Ctrl+A：选中整行输入。
    pub fn select_all(&mut self) {
        if self.open {
            self.line.select_all();
            self.cycle = None;
        }
    }

    /// 处理一个按键。回车提交时返回结果，并按类型写入记录。
    pub fn key(&mut self, key: ChatKey) -> Option<Submitted> {
        if !self.open {
            return None;
        }
        if !matches!(key, ChatKey::Tab | ChatKey::BackTab) {
            self.cycle = None;
        }
        match key {
            ChatKey::Escape => self.close(),
            ChatKey::Enter => return self.submit(),
            ChatKey::Backspace => self.line.backspace(),
            ChatKey::Delete => self.line.delete(),
            ChatKey::Left => self.line.left(),
            ChatKey::Right => self.line.right(),
            ChatKey::Home => self.line.home(),
            ChatKey::End => self.line.end(),
            ChatKey::Up => self.line.older(),
            ChatKey::Down => self.line.newer(),
            ChatKey::PageUp => self.scroll = (self.scroll + 5).min(self.log.len()),
            ChatKey::PageDown => self.scroll = self.scroll.saturating_sub(5),
            ChatKey::Tab => self.complete(true),
            ChatKey::BackTab => self.complete(false),
        }
        None
    }

    /// 现在该显示的候选，以及 Tab 选到了第几个。
    pub fn hints(&self) -> (Vec<Hint>, Option<usize>) {
        match &self.cycle {
            Some(cycle) => (cycle.list.clone(), cycle.at),
            None => (self.fresh_hints(), None),
        }
    }

    fn before_cursor(&self) -> (String, String) {
        let full = self.line.text();
        let (before, after) = split_at_char(&full, self.line.cursor());
        (before.to_owned(), after.to_owned())
    }

    fn fresh_hints(&self) -> Vec<Hint> {
        let (before, _) = self.before_cursor();
        hints(&before, !self.restrict_privileged, &self.names)
    }

    fn complete(&mut self, forward: bool) {
        if let Some(mut cycle) = self.cycle.take() {
            let len = cycle.list.len();
            if len == 0 {
                return;
            }
            let at = match (cycle.at, forward) {
                (None, true) => 0,
                (None, false) => len - 1,
                (Some(i), true) => (i + 1) % len,
                (Some(i), false) => (i + len - 1) % len,
            };
            cycle.at = Some(at);
            self.apply_completion(cycle);
            return;
        }
        let (before, after) = self.before_cursor();
        let list = hints(&before, !self.restrict_privileged, &self.names);
        if list.is_empty() {
            return;
        }
        if list.len() > 1 && forward {
            let lcp = common_prefix(&list);
            if lcp.chars().count() > before.chars().count() {
                if let Some(idx) = list.iter().position(|h| h.line == lcp) {
                    self.apply_completion(Cycle {
                        list,
                        at: Some(idx),
                        after,
                    });
                } else {
                    self.set_with_after(&lcp, &after);
                    self.cycle = Some(Cycle {
                        list,
                        at: None,
                        after,
                    });
                }
                return;
            }
        }
        let at = if forward { 0 } else { list.len() - 1 };
        self.apply_completion(Cycle {
            list,
            at: Some(at),
            after,
        });
    }

    fn apply_completion(&mut self, cycle: Cycle) {
        let Some(at) = cycle.at else {
            self.cycle = Some(cycle);
            return;
        };
        let mut chosen = cycle.list[at].line.clone();
        if cycle.list.len() == 1 {
            chosen.push(' ');
        }
        self.set_with_after(&chosen, &cycle.after);
        self.cycle = Some(cycle);
    }

    fn set_with_after(&mut self, prefix: &str, after: &str) {
        let cursor = prefix.chars().count();
        let full = format!("{prefix}{after}");
        self.line.set_with_cursor(&full, cursor);
    }

    fn submit(&mut self) -> Option<Submitted> {
        let text = self.line.take();
        let text = text.trim().to_string();
        if text.is_empty() {
            self.close();
            return None;
        }
        if text.starts_with('/') {
            return Some(match parse(&text) {
                Ok(c) => {
                    self.drafts.clear_cmd();
                    self.close();
                    Submitted::Command(c)
                }
                Err(e) => {
                    self.open = true;
                    self.line.set(&text);
                    self.cycle = None;
                    Submitted::Invalid(e)
                }
            });
        }
        self.drafts.clear_chat();
        self.close();
        Some(Submitted::Say(text))
    }
}

fn split_at_char(s: &str, char_idx: usize) -> (&str, &str) {
    let byte = s
        .char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(s.len());
    s.split_at(byte)
}

fn common_prefix(list: &[Hint]) -> String {
    let Some(first) = list.first() else {
        return String::new();
    };
    let mut prefix: Vec<char> = first.line.chars().collect();
    for hint in &list[1..] {
        let matched = prefix
            .iter()
            .copied()
            .zip(hint.line.chars())
            .take_while(|(a, b)| a == b)
            .count();
        prefix.truncate(matched);
        if prefix.is_empty() {
            break;
        }
    }
    prefix.into_iter().collect()
}
