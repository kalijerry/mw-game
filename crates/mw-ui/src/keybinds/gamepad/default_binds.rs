//! 从 `gamepad` 拆出：`default_binds`、`button_of`、`action_of` 等。

use super::*;

impl PadBinds {
    /// 构造默认手柄绑定表，各默认按键互不冲突。
    pub fn default_binds() -> Self {
        let mut bindings = BTreeMap::new();
        for &(action, button) in &DEFAULT_BINDS {
            bindings.insert(action_id(action), button);
        }
        Self { bindings }
    }

    /// 查询动作当前绑定的手柄按键。
    pub fn button_of(&self, action: Action) -> Option<PadButton> {
        self.bindings.get(&action_id(action)).copied()
    }

    /// 查询手柄按键当前绑定的动作。
    pub fn action_of(&self, button: PadButton) -> Option<Action> {
        ACTIONS
            .iter()
            .map(|entry| entry.0)
            .find(|&action| self.button_of(action) == Some(button))
    }

    /// 把手柄按键绑给指定动作；若按键已被其他动作占用则互换并返回被换走的动作。
    pub fn rebind(&mut self, action: Action, button: PadButton) -> Option<Action> {
        let key = action_id(action);
        let old = self.bindings.get(&key).copied();
        let other = self.action_of(button).filter(|&a| a != action);
        if let Some(other_action) = other {
            let other_key = action_id(other_action);
            if let Some(prev) = old {
                self.bindings.insert(other_key, prev);
            } else {
                self.bindings.remove(&other_key);
            }
        }
        self.bindings.insert(key, button);
        other
    }

    /// 恢复为默认手柄绑定。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl GridFocus {
    /// 创建从下标 `0` 开始的网格焦点。
    pub fn new(cols: usize, len: usize, wrap: bool) -> Self {
        Self {
            index: 0,
            cols,
            len,
            wrap,
        }
    }

    /// 按方向移动焦点并返回新下标。列数或格数为 `0` 时安全返回 `0`。
    pub fn move_dir(&mut self, dir: NavDir) -> usize {
        if self.len == 0 || self.cols == 0 {
            self.index = 0;
            return 0;
        }
        self.index = self.index.min(self.len - 1);
        let (row, col) = (self.index / self.cols, self.index % self.cols);
        let rows = self.len.div_ceil(self.cols);
        let row_end = ((row + 1) * self.cols).min(self.len) - 1;
        let last = self.len - 1;
        self.index = match dir {
            NavDir::Left if col > 0 => self.index - 1,
            NavDir::Left if self.wrap => row_end,
            NavDir::Right if self.index < row_end => self.index + 1,
            NavDir::Right if self.wrap => row * self.cols,
            NavDir::Up if row > 0 => self.index - self.cols,
            NavDir::Up if self.wrap => ((rows - 1) * self.cols + col).min(last),
            NavDir::Down if row + 1 < rows => (self.index + self.cols).min(last),
            NavDir::Down if self.wrap => col.min(last),
            _ => self.index,
        };
        self.index
    }
}
