//! 指挥台（[`Scene::Console`]）的可改键动作：默认键、名称和按场景认键。
//!
//! Esc 离开指挥台是写死的，不在表里。

use super::{Action, KeyBinds};
use mw_keymap::{ActionDef, Keymap, Scene};

/// 指挥台里可以改键的动作。声明顺序与 [`CONSOLE_ACTIONS`] 一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleAction {
    /// 镜头前移。
    Forward,
    /// 镜头后移。
    Back,
    /// 镜头左移。
    Left,
    /// 镜头右移。
    Right,
    /// 向左转视角。
    TurnLeft,
    /// 向右转视角。
    TurnRight,
    /// 切换正俯视。
    TopView,
    /// 按住拖框标记。
    Select,
    /// 撤掉正在拖的框。
    CancelDrag,
    /// 下挖。
    Dig,
    /// 加高。
    Fill,
    /// 整平。
    Level,
    /// 撤销工单。
    CancelOrder,
    /// 走开后是否继续施工。
    KeepSite,
    /// 分层切开下移一层。
    CutDown,
    /// 分层切开上移一层。
    CutUp,
    /// 复原分层切开。
    CutReset,
    /// 下挖、加高少一层。
    LayersLess,
    /// 下挖、加高多一层。
    LayersMore,
    /// 撤掉最后一块标记。
    ClearMark,
}

/// 动作、界面名称的 i18n 键和默认键。
pub const CONSOLE_ACTIONS: [(ConsoleAction, &str, &str); 20] = {
    use ConsoleAction as A;
    [
        (A::Forward, "key.action.console_forward", "KeyW"),
        (A::Back, "key.action.console_back", "KeyS"),
        (A::Left, "key.action.console_left", "KeyA"),
        (A::Right, "key.action.console_right", "KeyD"),
        (A::TurnLeft, "key.action.console_turn_left", "KeyQ"),
        (A::TurnRight, "key.action.console_turn_right", "KeyE"),
        (A::TopView, "key.action.console_top_view", "KeyV"),
        (A::Select, "key.action.console_select", "MouseLeft"),
        (
            A::CancelDrag,
            "key.action.console_cancel_drag",
            "MouseRight",
        ),
        (A::Dig, "key.action.console_dig", "KeyX"),
        (A::Fill, "key.action.console_fill", "KeyF"),
        (A::Level, "key.action.console_level", "KeyG"),
        (A::CancelOrder, "key.action.console_cancel_order", "KeyC"),
        (A::KeepSite, "key.action.console_keep_site", "KeyK"),
        (A::CutDown, "key.action.console_cut_down", "BracketLeft"),
        (A::CutUp, "key.action.console_cut_up", "BracketRight"),
        (A::CutReset, "key.action.console_cut_reset", "Backslash"),
        (A::LayersLess, "key.action.console_layers_less", "Minus"),
        (A::LayersMore, "key.action.console_layers_more", "Equal"),
        (A::ClearMark, "key.action.console_clear_mark", "Backspace"),
    ]
};

impl ConsoleAction {
    /// 登记表里的 id。
    pub fn id(self) -> String {
        let name = CONSOLE_ACTIONS[self as usize].1;
        format!("mw:{}", name.trim_start_matches("key.action."))
    }

    /// 由 id 找回指挥台动作。
    pub fn from_id(id: &str) -> Option<Self> {
        CONSOLE_ACTIONS.iter().map(|a| a.0).find(|a| a.id() == id)
    }
}

/// 指挥台里一个键认出来的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleHit {
    /// 指挥台自己的动作。
    Console(ConsoleAction),
    /// 落到全局层的自带动作。
    Global(Action),
}

impl KeyBinds {
    /// 指挥台动作当前的键名；解绑了返回空串。
    pub fn console_key(&self, a: ConsoleAction) -> &str {
        self.map.binding(&a.id())
    }

    /// 坐在指挥台里按下 `chord` 认成什么：先认带修饰键的组合，没绑再认单键。
    pub fn console_hit(&self, chord: &str) -> Option<ConsoleHit> {
        let plain = mw_keymap::split_chord(chord).3;
        let find = |k| self.map.resolve(k, &Scene::Console, false);
        let def = find(chord).or_else(|| find(plain))?;
        ConsoleAction::from_id(&def.id)
            .map(ConsoleHit::Console)
            .or_else(|| Action::from_id(&def.id).map(ConsoleHit::Global))
    }
}

/// 将指挥台动作登记进 [`Keymap`]。
pub(super) fn register(map: &mut Keymap) {
    for (action, name, key) in CONSOLE_ACTIONS {
        let def = ActionDef {
            id: action.id(),
            name: name.to_string(),
            scene: Scene::Console,
            suggested: key.to_string(),
        };
        // 自带动作的 id 由本表生成，不会重复。
        let _ = map.add_builtin(def);
    }
}
