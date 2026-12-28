//! 界面使用的输入事件。按键映射由客户端完成，界面只认动作与修饰键状态。

/// 单帧纯视觉动效步长的安全上限（100ms），防止切后台恢复产生跳变。
pub const MAX_TICK_DT: f32 = 0.1;

/// 将宿主传入的帧间隔夹紧到 `[0.0, MAX_TICK_DT]`，非有限值归一为 `0.0`。
pub fn clamp_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, MAX_TICK_DT)
    } else {
        0.0
    }
}

/// 鼠标按键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// 键盘修饰键快照，随按键、点击和滚轮事件一并透传。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
    };

    pub const fn shift_only(shift: bool) -> Self {
        Self {
            shift,
            ctrl: false,
            alt: false,
        }
    }

    pub const fn any(self) -> bool {
        self.shift || self.ctrl || self.alt
    }
}

/// 逻辑界面按键动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Inventory,
    Recipes,
    SwapHands,
    /// 指着格子丢出一件。
    Drop,
    /// 指着格子丢出整堆（丢弃键加 Ctrl）。
    DropStack,
    Number(u8),
    Left,
    Right,
    Up,
    Down,
    Enter,
    Tab,
    Backspace,
    /// 输入框全选（打字时的 Ctrl+A）。
    SelectAll,
    PrevPage,
    NextPage,
    BookmarkToggle,
    BookmarkSaveRecipe,
    BookmarkSaveChain,
    LookupRecipes,
    LookupUses,
    ChainAutoCraft,
    ToggleRecipeOverlay,
    LookupBack,
    LookupForward,
    /// 无修饰键上下文动作菜单（手柄 Select / 触控辅助）。
    ContextMenu,
}

/// 界面事件流。
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    Move {
        x: f32,
        y: f32,
    },
    Press {
        button: Button,
        shift: bool,
    },
    PressMod {
        button: Button,
        mods: Modifiers,
    },
    Release {
        button: Button,
    },
    DoubleClick {
        shift: bool,
    },
    Scroll(i32),
    ScrollMod {
        delta: i32,
        mods: Modifiers,
    },
    Key(Key),
    KeyMod {
        key: Key,
        mods: Modifiers,
    },
    Char(char),
    /// 宿主剪贴板粘贴文本（由 `egui::Event::Paste` 翻译而来）。
    Paste(String),
    /// 客户端纯视觉帧时间步进（单位秒，内部夹紧至 `0.0..=0.1`），严禁写入模拟状态。
    Tick {
        dt: f32,
    },
}

impl UiEvent {
    pub const fn press(button: Button, mods: Modifiers) -> Self {
        if mods.ctrl || mods.alt {
            Self::PressMod { button, mods }
        } else {
            Self::Press {
                button,
                shift: mods.shift,
            }
        }
    }

    pub const fn scroll(delta: i32, mods: Modifiers) -> Self {
        if mods.any() {
            Self::ScrollMod { delta, mods }
        } else {
            Self::Scroll(delta)
        }
    }

    pub const fn key_with_mods(key: Key, mods: Modifiers) -> Self {
        if mods.any() {
            Self::KeyMod { key, mods }
        } else {
            Self::Key(key)
        }
    }

    pub const fn modifiers(&self) -> Modifiers {
        match self {
            Self::Press { shift, .. } | Self::DoubleClick { shift } => {
                Modifiers::shift_only(*shift)
            }
            Self::PressMod { mods, .. }
            | Self::ScrollMod { mods, .. }
            | Self::KeyMod { mods, .. } => *mods,
            _ => Modifiers::NONE,
        }
    }

    pub const fn shift(&self) -> bool {
        self.modifiers().shift
    }

    pub const fn press_info(&self) -> Option<(Button, Modifiers)> {
        match self {
            Self::Press { button, shift } => Some((*button, Modifiers::shift_only(*shift))),
            Self::PressMod { button, mods } => Some((*button, *mods)),
            _ => None,
        }
    }

    pub const fn scroll_info(&self) -> Option<(i32, Modifiers)> {
        match self {
            Self::Scroll(delta) => Some((*delta, Modifiers::NONE)),
            Self::ScrollMod { delta, mods } => Some((*delta, *mods)),
            _ => None,
        }
    }

    pub const fn key_info(&self) -> Option<(Key, Modifiers)> {
        match self {
            Self::Key(key) => Some((*key, Modifiers::NONE)),
            Self::KeyMod { key, mods } => Some((*key, *mods)),
            _ => None,
        }
    }

    /// 降级为不带额外 `Ctrl`/`Alt` 修饰键变体的兼容事件，供既有屏幕复用。
    pub fn legacy(&self) -> Self {
        match self {
            Self::KeyMod { key, .. } => Self::Key(*key),
            Self::PressMod { button, mods } => Self::Press {
                button: *button,
                shift: mods.shift,
            },
            Self::ScrollMod { delta, .. } => Self::Scroll(*delta),
            other => other.clone(),
        }
    }
}

pub(crate) fn is_left_press(ev: &UiEvent) -> bool {
    matches!(ev.press_info(), Some((Button::Left, _)))
}
