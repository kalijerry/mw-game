//! 配方窗口的 64 步双向查询历史（后退 + 前进双栈，新跳转自动截断前进分支）。

/// 双向历史单侧最大深度。
pub const MAX_HISTORY: usize = 64;

/// 通用双向查询历史，维护当前视图与最多 [`MAX_HISTORY`] 步的后退/前进栈。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookupHistory<T> {
    current: Option<T>,
    back: Vec<T>,
    forward: Vec<T>,
}

impl<T> Default for LookupHistory<T> {
    fn default() -> Self {
        Self {
            current: None,
            back: Vec::new(),
            forward: Vec::new(),
        }
    }
}

impl<T: PartialEq> LookupHistory<T> {
    /// 推入新视图：将当前视图压入后退栈并截断前进分支；超限时淘汰最旧项。
    pub fn push(&mut self, next: T) {
        if self.current.as_ref() == Some(&next) {
            return;
        }
        if let Some(prev) = self.current.take() {
            push_capped(&mut self.back, prev);
        }
        self.forward.clear();
        self.current = Some(next);
    }

    /// 后退一步；后退栈为空时返回 `false`（不改动当前视图）。
    pub fn go_back(&mut self) -> bool {
        let Some(prev) = self.back.pop() else {
            return false;
        };
        if let Some(cur) = self.current.replace(prev) {
            push_capped(&mut self.forward, cur);
        }
        true
    }

    /// 前进一步；前进栈为空时返回 `false`。
    pub fn go_forward(&mut self) -> bool {
        let Some(next) = self.forward.pop() else {
            return false;
        };
        if let Some(cur) = self.current.replace(next) {
            push_capped(&mut self.back, cur);
        }
        true
    }

    /// 清空当前视图与前后历史。
    pub fn clear(&mut self) {
        self.current = None;
        self.back.clear();
        self.forward.clear();
    }

    /// 当前视图只读引用。
    pub fn current(&self) -> Option<&T> {
        self.current.as_ref()
    }

    /// 当前视图可变引用。
    pub fn current_mut(&mut self) -> Option<&mut T> {
        self.current.as_mut()
    }

    /// 是否存在可后退的历史步骤。
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// 是否存在可前进的历史步骤。
    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// 返回 `(后退步数, 前进步数)`。
    pub fn depths(&self) -> (usize, usize) {
        (self.back.len(), self.forward.len())
    }
}

fn push_capped<T>(stack: &mut Vec<T>, value: T) {
    stack.push(value);
    if stack.len() > MAX_HISTORY {
        stack.remove(0);
    }
}
