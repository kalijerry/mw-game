//! 自定义按键：把玩家按下的物理键翻译成各功能原本认的键，其余代码不必关心改键。

use mw_keymap::Scene;
use mw_ui::keybinds::ACTIONS;
use mw_ui::{Action, KeyBinds};
use winit::keyboard::KeyCode;

mod state;
pub use state::InputState;

/// 快捷望远翻译后的内部键，和玩家绑定的实体键分开。
pub(super) const QUICK_ZOOM_KEY: KeyCode = KeyCode::F14;

/// 动作原本认的键。攻击和使用没有键盘原键，由鼠标路径处理。
pub(crate) fn canonical(a: Action) -> Option<KeyCode> {
    const DIGITS: [KeyCode; 9] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    Some(match a {
        Action::Forward => KeyCode::KeyW,
        Action::Back => KeyCode::KeyS,
        Action::Left => KeyCode::KeyA,
        Action::Right => KeyCode::KeyD,
        Action::Jump => KeyCode::Space,
        Action::Sneak => KeyCode::ShiftLeft,
        Action::Sprint => KeyCode::ControlLeft,
        // 原键取一个键盘上没有的键，不占任何实体键。
        Action::Crawl => KeyCode::F13,
        Action::Inventory => KeyCode::KeyE,
        Action::Recipes => KeyCode::KeyK,
        Action::SwapHands => KeyCode::KeyF,
        Action::Drop => KeyCode::KeyQ,
        Action::ToggleMode => KeyCode::KeyC,
        Action::HideHud => KeyCode::F1,
        Action::DebugInfo => KeyCode::F3,
        Action::ProbePanel => KeyCode::F6,
        Action::OpenDebugger => KeyCode::F9,
        Action::LookPanel => KeyCode::F7,
        Action::Screenshot => KeyCode::F2,
        Action::Slot(n) => *DIGITS.get(n as usize)?,
        Action::ChainMine => KeyCode::Backquote,
        Action::Chat => KeyCode::KeyT,
        Action::Command => KeyCode::Slash,
        Action::Map => KeyCode::KeyM,
        Action::Quests => KeyCode::F4,
        Action::Fullscreen => KeyCode::F11,
        Action::CameraView => KeyCode::F5,
        Action::PlayerList => KeyCode::Tab,
        Action::Interact => KeyCode::KeyR,
        Action::Wheel => KeyCode::KeyV,
        Action::Palette => KeyCode::KeyP,
        Action::SelectCorner => KeyCode::KeyN,
        Action::BlueprintCopy => KeyCode::KeyG,
        Action::BlueprintPaste => KeyCode::KeyH,
        Action::ApplyRecipe => KeyCode::KeyJ,
        Action::Dash => KeyCode::AltLeft,
        Action::MapEnlarge => KeyCode::KeyZ,
        Action::MapZoomIn => KeyCode::KeyI,
        Action::MapZoomOut => KeyCode::KeyO,
        Action::MapInfo => KeyCode::KeyY,
        Action::FlySpeed => KeyCode::KeyX,
        Action::QuickZoom => QUICK_ZOOM_KEY,
        // 下面这些没有原键，按动作直接执行。
        Action::SelectClear
        | Action::BlueprintRotate
        | Action::BlueprintMirror
        | Action::BuildMaterials
        | Action::ChatEnter
        | Action::MapRecenter
        | Action::Debug(_) => return None,
        Action::Attack | Action::Use | Action::PickBlock => return None,
    })
}

/// 认键时的处境：当前场景和是否在飞。
pub type At = (Scene, bool);

/// 按场景认键：当前场景和它下面的层先认，认不到再看别的层（开着窗口时按住的走动键
/// 关窗后仍然有效）。先认带修饰键的组合，没绑再认单键。
pub fn action_for(binds: &KeyBinds, chord: &str, at: &At) -> Option<Action> {
    let (scene, flying) = at;
    let window = *scene == Scene::Window;
    let plain = mw_keymap::split_chord(chord).3;
    // 小键盘的回车和斜杠没单独绑时，当主键区的认。
    let alias = match plain {
        "NumpadEnter" => "Enter",
        "NumpadDivide" => "Slash",
        _ => plain,
    };
    let keys = [chord, plain, alias];
    keys.iter()
        .find_map(|k| binds.action_at(k, scene, *flying))
        .or_else(|| keys.iter().find_map(|k| binds.action_in(k, window)))
}

/// 键名对应的攻击或使用动作；其余动作返回 `None`。
pub fn pointer_action(binds: &KeyBinds, chord: &str, at: &At) -> Option<Action> {
    action_for(binds, chord, at)
        .filter(|a| matches!(a, Action::Attack | Action::Use | Action::PickBlock))
}

/// 绑在键名（多半是鼠标键）上的键盘类动作，翻成它原本认的键。
pub fn mapped_key(binds: &KeyBinds, chord: &str, at: &At) -> Option<KeyCode> {
    action_for(binds, chord, at).and_then(canonical)
}

/// 鼠标键的键名。
pub fn mouse_name(b: winit::event::MouseButton) -> String {
    use winit::event::MouseButton as M;
    match b {
        M::Left => "MouseLeft".into(),
        M::Right => "MouseRight".into(),
        M::Middle => "MouseMiddle".into(),
        M::Back => "MouseBack".into(),
        M::Forward => "MouseForward".into(),
        M::Other(n) => format!("Mouse{n}"),
    }
}

/// 物理键翻成功能认的键。`chord` 是带上按着的修饰键后的名字。键绑给了某个动作，
/// 就当成那个动作的原键；键原本属于某个动作、现在被改走了，就当没按（`None`）；其余键原样放行。
pub fn translate(binds: &KeyBinds, key: KeyCode, chord: &str, at: &At) -> Option<KeyCode> {
    if let Some(k) = action_for(binds, chord, at).and_then(canonical) {
        return Some(k);
    }
    if ACTIONS.iter().any(|a| canonical(a.0) == Some(key)) {
        return None;
    }
    Some(key)
}

#[cfg(test)]
mod tests;
