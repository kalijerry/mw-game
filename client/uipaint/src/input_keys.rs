//! 组合键 chord 解析与全部 `Scene::Window` 图鉴热键映射表。

use crate::input::parse_key;
use egui::{Key as K, Modifiers};
use mw_ui::keybinds::{LookupAction, LOOKUP_ACTIONS};
use mw_ui::{Action, Key, KeyBinds};

/// 单条已解析的键盘组合绑定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyBinding {
    pub key: Option<K>,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl KeyBinding {
    /// 解析 `mw-keymap` 组合键字符串（如 `Ctrl+Shift+KeyA`、`Backspace`）。
    pub fn parse(chord: &str) -> Self {
        let (ctrl, alt, shift, main) = mw_keymap::split_chord(chord);
        Self {
            key: parse_key(main),
            ctrl,
            alt,
            shift,
        }
    }

    pub const fn is_plain(self) -> bool {
        !self.ctrl && !self.alt && !self.shift
    }

    fn matches(self, key: K, held: Modifiers, want_plain: bool) -> bool {
        if self.key != Some(key) {
            return false;
        }
        if want_plain {
            self.is_plain()
        } else {
            !self.is_plain()
                && self.ctrl == held.ctrl
                && self.alt == held.alt
                && self.shift == held.shift
        }
    }
}

/// 可改的界面按键表。打字模式下字母键不触发，直接作为文字输入；
/// `None` 表示当前绑定无法映射为键盘键，不会回退触发默认键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyMap {
    pub inventory: Option<K>,
    pub recipes: Option<K>,
    pub swap_hands: Option<K>,
    /// 丢弃键，只在开着窗口时认；按着 Ctrl 丢整堆。
    pub drop: Option<K>,
    /// 上面三个全局键各自要求的 `(ctrl, alt, shift)`；全假表示单键绑定。
    pub mods: [(bool, bool, bool); 3],
    /// 全部 `Scene::Window` 图鉴与收藏栏绑定，顺序与 [`LOOKUP_ACTIONS`] 一致。
    pub lookup: [KeyBinding; 9],
}

fn default_lookup() -> [KeyBinding; 9] {
    std::array::from_fn(|i| KeyBinding::parse(LOOKUP_ACTIONS[i].2))
}

impl Default for KeyMap {
    fn default() -> Self {
        Self {
            inventory: Some(K::E),
            recipes: Some(K::K),
            swap_hands: Some(K::F),
            drop: Some(K::Q),
            mods: [(false, false, false); 3],
            lookup: default_lookup(),
        }
    }
}

impl KeyMap {
    /// 由物理键名（`KeyE`、`F2`、`BracketLeft` 等）建基础键位表；
    /// 无法映射为键盘键的绑定保持为 `None`，不回退默认键。
    pub fn from_names(inventory: &str, recipes: &str, swap_hands: &str) -> Self {
        let split = [inventory, recipes, swap_hands].map(mw_keymap::split_chord);
        let [a, b, c] = split.map(|(_, _, _, key)| parse_key(key));
        Self {
            inventory: a,
            recipes: b,
            swap_hands: c,
            drop: Some(K::Q),
            mods: split.map(|(ctrl, alt, shift, _)| (ctrl, alt, shift)),
            lookup: default_lookup(),
        }
    }

    /// 从完整 [`KeyBinds`] 构建包含全局键与全部 `Scene::Window` 图鉴热键的映射表。
    pub fn from_binds(binds: &KeyBinds, recipes_enabled: bool) -> Self {
        // 玩家把这个键绑给了别处时，默认键让开。
        let live = |a: Action| {
            if binds.keymap().yields(&a.id()) {
                ""
            } else {
                binds.key(a)
            }
        };
        let recipe_key = if recipes_enabled {
            live(Action::Recipes)
        } else {
            ""
        };
        let mut out =
            Self::from_names(live(Action::Inventory), recipe_key, live(Action::SwapHands));
        out.drop = parse_key(live(Action::Drop));
        out.lookup = std::array::from_fn(|i| {
            let action = LOOKUP_ACTIONS[i].0;
            let chord = if recipes_enabled && !binds.keymap().yields(&action.id()) {
                binds.lookup_key(action)
            } else {
                ""
            };
            KeyBinding::parse(chord)
        });
        out
    }

    /// 查一条具体的图鉴动作绑定。
    pub fn lookup_binding(&self, action: LookupAction) -> KeyBinding {
        let idx = LOOKUP_ACTIONS
            .iter()
            .position(|(a, _, _)| *a == action)
            .unwrap_or(0);
        self.lookup[idx]
    }

    /// 匹配按键与修饰键：组合键优先于单键；窗口打开时 `Scene::Window` 优先于全局键。
    pub fn resolve(&self, key: K, held: Modifiers, window_open: bool) -> Option<Key> {
        let find_lookup = |plain: bool| {
            self.lookup
                .iter()
                .zip(LOOKUP_ACTIONS)
                .find_map(|(bind, (action, _, _))| {
                    bind.matches(key, held, plain).then(|| action.to_ui_key())
                })
        };
        let find_global = |plain: bool| {
            let globals = [
                (self.inventory, self.mods[0], Key::Inventory),
                (self.recipes, self.mods[1], Key::Recipes),
                (self.swap_hands, self.mods[2], Key::SwapHands),
            ];
            globals.into_iter().find_map(|(k, (c, a, s), ev)| {
                let bind = KeyBinding {
                    key: k,
                    ctrl: c,
                    alt: a,
                    shift: s,
                };
                bind.matches(key, held, plain).then_some(ev)
            })
        };
        let find_drop = || {
            (self.drop == Some(key)).then_some(if held.ctrl { Key::DropStack } else { Key::Drop })
        };
        if window_open {
            find_lookup(false)
                .or_else(|| find_global(false))
                .or_else(|| find_lookup(true))
                .or_else(|| find_global(true))
                .or_else(find_drop)
        } else {
            find_global(false).or_else(|| find_global(true))
        }
    }
}
