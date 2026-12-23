//! 配方图鉴与收藏栏的 `Scene::Window` 热键定义、默认组合键与 i18n 标签映射。

use mw_keymap::{ActionDef, Keymap, Scene};

use crate::input::Key;

/// 窗口内配方图鉴与收藏栏专用的可改键动作（均属于 [`Scene::Window`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LookupAction {
    /// 收藏或取消收藏当前悬停物品（默认 `KeyA`）。
    BookmarkToggle,
    /// 收藏当前配方（默认 `Shift+KeyA`）。
    BookmarkSaveRecipe,
    /// 递归收藏整条工艺链（默认 `Ctrl+Shift+KeyA`）。
    BookmarkSaveChain,
    /// 查询悬停物品的制作配方（默认 `KeyR`）。
    LookupRecipes,
    /// 查询悬停物品的用途（默认 `KeyU`）。
    LookupUses,
    /// 自底向上一键连锁合成（默认 `Shift+KeyC`）。
    ChainAutoCraft,
    /// 显示或隐藏图鉴左右侧栏（默认 `Ctrl+KeyO`）。
    ToggleRecipeOverlay,
    /// 配方历史后退（默认 `Backspace`，另兼容鼠标侧键 Back）。
    LookupBack,
    /// 配方历史前进（默认 `Shift+Backspace`，另兼容鼠标侧键 Forward）。
    LookupForward,
}

/// 图鉴动作、i18n 名称键与默认物理组合键表。
pub const LOOKUP_ACTIONS: [(LookupAction, &str, &str); 9] = [
    (
        LookupAction::BookmarkToggle,
        "key.action.bookmark_toggle",
        "KeyA",
    ),
    (
        LookupAction::BookmarkSaveRecipe,
        "key.action.bookmark_save_recipe",
        "Shift+KeyA",
    ),
    (
        LookupAction::BookmarkSaveChain,
        "key.action.bookmark_save_chain",
        "Ctrl+Shift+KeyA",
    ),
    (
        LookupAction::LookupRecipes,
        "key.action.lookup_recipes",
        "KeyR",
    ),
    (LookupAction::LookupUses, "key.action.lookup_uses", "KeyU"),
    (
        LookupAction::ChainAutoCraft,
        "key.action.chain_autocraft",
        "Shift+KeyC",
    ),
    (
        LookupAction::ToggleRecipeOverlay,
        "key.action.toggle_overlay",
        "Ctrl+KeyO",
    ),
    (
        LookupAction::LookupBack,
        "key.action.lookup_back",
        "Backspace",
    ),
    (
        LookupAction::LookupForward,
        "key.action.lookup_forward",
        "Shift+Backspace",
    ),
];

fn index(a: LookupAction) -> usize {
    LOOKUP_ACTIONS.iter().position(|x| x.0 == a).unwrap_or(0)
}

impl LookupAction {
    /// 按键登记表中的稳定标识（`mw:<name>`）。
    pub fn id(self) -> String {
        let name = LOOKUP_ACTIONS[index(self)].1;
        format!("mw:{}", name.trim_start_matches("key.action."))
    }

    /// 由登记表标识反查图鉴动作。
    pub fn from_id(id: &str) -> Option<Self> {
        LOOKUP_ACTIONS.iter().map(|a| a.0).find(|a| a.id() == id)
    }

    /// 动作名称对应的 i18n 键。
    pub fn name_key(self) -> &'static str {
        LOOKUP_ACTIONS[index(self)].1
    }

    /// 动作的默认物理组合键名。
    pub fn default_key(self) -> &'static str {
        LOOKUP_ACTIONS[index(self)].2
    }

    /// 动作所属场景（固定为 [`Scene::Window`]）。
    pub fn scene(self) -> Scene {
        Scene::Window
    }

    /// 翻译到界面层使用的逻辑键。
    pub fn to_ui_key(self) -> Key {
        match self {
            Self::BookmarkToggle => Key::BookmarkToggle,
            Self::BookmarkSaveRecipe => Key::BookmarkSaveRecipe,
            Self::BookmarkSaveChain => Key::BookmarkSaveChain,
            Self::LookupRecipes => Key::LookupRecipes,
            Self::LookupUses => Key::LookupUses,
            Self::ChainAutoCraft => Key::ChainAutoCraft,
            Self::ToggleRecipeOverlay => Key::ToggleRecipeOverlay,
            Self::LookupBack => Key::LookupBack,
            Self::LookupForward => Key::LookupForward,
        }
    }
}

/// 将全部图鉴与收藏栏 `Scene::Window` 动作登记进 [`Keymap`]。
pub(crate) fn register(map: &mut Keymap) {
    for (action, name, key) in LOOKUP_ACTIONS {
        let def = ActionDef {
            id: action.id(),
            name: name.to_string(),
            scene: Scene::Window,
            suggested: key.to_string(),
        };
        let _ = map.add_builtin(def);
    }
}
