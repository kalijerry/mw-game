//! 输入行：带光标的单行文本编辑，和上下键翻历史。

#[derive(Clone, Debug, Default)]
pub struct InputLine {
    text: Vec<char>,
    cursor: usize,
    history: Vec<String>,
    /// 正在翻的历史位置，`None` 表示当前是新输入。
    browsing: Option<usize>,
    draft: String,
    /// 整行选中：接着打字或退格换掉整行。
    selected: bool,
}

const MAX_LEN: usize = 256;
const MAX_HISTORY: usize = 50;

impl InputLine {
    /// 刚提交的那一行原文。
    pub fn last_submitted(&self) -> Option<&str> {
        self.history.last().map(String::as_str)
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// 光标位置，按字符数。
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn selected(&self) -> bool {
        self.selected
    }

    pub fn select_all(&mut self) {
        self.selected = !self.text.is_empty();
    }

    /// 取消选中；`erase` 时连选中的内容一起删掉，返回是否删了。
    fn unselect(&mut self, erase: bool) -> bool {
        let erased = std::mem::take(&mut self.selected) && erase;
        if erased {
            self.text.clear();
            self.cursor = 0;
        }
        erased
    }

    pub fn set(&mut self, s: &str) {
        self.selected = false;
        self.text = s.chars().take(MAX_LEN).collect();
        self.cursor = self.text.len();
    }

    /// 设置输入内容与光标位置（按字符数，超长与越界均截断）。
    pub fn set_with_cursor(&mut self, s: &str, cursor: usize) {
        self.selected = false;
        self.text = s.chars().take(MAX_LEN).collect();
        self.cursor = cursor.min(self.text.len());
    }

    pub fn clear(&mut self) {
        self.selected = false;
        self.text.clear();
        self.cursor = 0;
        self.browsing = None;
    }

    /// 在光标处插入文字，控制字符丢弃，超长截断。
    pub fn insert(&mut self, s: &str) {
        let mut typed = s.chars().filter(|c| !c.is_control()).peekable();
        if typed.peek().is_some() {
            self.unselect(true);
        }
        for c in typed {
            if self.text.len() >= MAX_LEN {
                break;
            }
            self.text.insert(self.cursor, c);
            self.cursor += 1;
        }
    }

    pub fn backspace(&mut self) {
        if !self.unselect(true) && self.cursor > 0 {
            self.cursor -= 1;
            self.text.remove(self.cursor);
        }
    }

    pub fn delete(&mut self) {
        if !self.unselect(true) && self.cursor < self.text.len() {
            self.text.remove(self.cursor);
        }
    }

    pub fn left(&mut self) {
        self.selected = false;
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.selected = false;
        self.cursor = (self.cursor + 1).min(self.text.len());
    }

    pub fn home(&mut self) {
        self.selected = false;
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.selected = false;
        self.cursor = self.text.len();
    }

    /// 取走本行并记入历史（空行和与上一条相同的行不记）。
    pub fn take(&mut self) -> String {
        let s = self.text();
        self.clear();
        if !s.trim().is_empty() && self.history.last() != Some(&s) {
            self.history.push(s.clone());
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
        }
        s
    }

    /// 上一条历史。
    pub fn older(&mut self) {
        let next = match self.browsing {
            None if self.history.is_empty() => return,
            None => {
                self.draft = self.text();
                self.history.len() - 1
            }
            Some(0) => 0,
            Some(i) => i - 1,
        };
        self.browsing = Some(next);
        let s = self.history[next].clone();
        self.set(&s);
    }

    /// 下一条历史，翻到头回到没发出的草稿。
    pub fn newer(&mut self) {
        match self.browsing {
            None => {}
            Some(i) if i + 1 < self.history.len() => {
                self.browsing = Some(i + 1);
                let s = self.history[i + 1].clone();
                self.set(&s);
            }
            Some(_) => {
                self.browsing = None;
                let d = std::mem::take(&mut self.draft);
                self.set(&d);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InputLine;

    #[test]
    fn typing_or_erasing_replaces_a_selected_line() {
        let mut line = InputLine::default();
        line.set("/time day");
        line.select_all();
        line.insert("h");
        assert_eq!(line.text(), "h");
        line.select_all();
        line.backspace();
        assert_eq!(line.text(), "");
        line.set("ab");
        line.select_all();
        line.left();
        line.insert("c");
        assert_eq!(line.text(), "acb");
    }
}
