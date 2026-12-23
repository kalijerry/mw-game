//! `egui` `AccessKit` 树更新解析与角色映射。

use crate::agent::ui_scan::UiElement;
use crate::agent::ui_tree::{elem_to_node, role_str};
use egui::accesskit::{self, Action as AkAction, Node as AkNode, Role as AkRole, Toggled};
use mw_playtest::{UiNode, UiRole, UiSource};

/// 将 `egui::accesskit::Role` 映射到统一 [`UiRole`]。
pub fn map_accesskit_role(role: AkRole) -> UiRole {
    match role {
        AkRole::Window => UiRole::Window,
        AkRole::Dialog => UiRole::Dialog,
        AkRole::Pane | AkRole::Group | AkRole::ScrollView | AkRole::GenericContainer => {
            UiRole::Panel
        }
        AkRole::Label => UiRole::Label,
        AkRole::Button | AkRole::MenuItem | AkRole::Link => UiRole::Button,
        AkRole::CheckBox | AkRole::Switch | AkRole::RadioButton => UiRole::Toggle,
        AkRole::Slider | AkRole::SpinButton => UiRole::Slider,
        AkRole::TextInput | AkRole::MultilineTextInput | AkRole::SearchInput | AkRole::ComboBox => {
            UiRole::TextInput
        }
        AkRole::List | AkRole::TabList | AkRole::Menu => UiRole::List,
        AkRole::ListItem => UiRole::ListItem,
        AkRole::Tab => UiRole::Tab,
        AkRole::ProgressIndicator => UiRole::Progress,
        AkRole::Tooltip => UiRole::Tooltip,
        _ => UiRole::Unknown,
    }
}

fn hovered_node(
    update: &accesskit::TreeUpdate,
    root_id: Option<accesskit::NodeId>,
    pointer: Option<[f32; 2]>,
) -> Option<accesskit::NodeId> {
    let [px, py] = pointer?;
    update
        .nodes
        .iter()
        .filter(|(id, n)| Some(*id) != root_id && !n.is_hidden())
        .filter_map(|(id, n)| {
            let b = n.bounds()?;
            let (w, h) = ((b.x1 - b.x0) as f32, (b.y1 - b.y0) as f32);
            let inside = w > 0.0
                && h > 0.0
                && px >= b.x0 as f32
                && px < b.x1 as f32
                && py >= b.y0 as f32
                && py < b.y1 as f32;
            inside.then_some((*id, w * h))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

fn ak_actions(ak: &AkNode) -> Vec<String> {
    let mut actions = Vec::new();
    if ak.supports_action(AkAction::Click) {
        actions.push("click".to_string());
    }
    if ak.supports_action(AkAction::SetValue) {
        actions.push("set_value".to_string());
    }
    if ak.supports_action(AkAction::ScrollUp) || ak.supports_action(AkAction::ScrollDown) {
        actions.push("scroll".to_string());
    }
    actions
}

/// 将 `egui` `AccessKit` 的 [`accesskit::TreeUpdate`] 解析为统一节点与兼容元素。
pub fn parse_accesskit_update(
    update: &accesskit::TreeUpdate,
    pointer: Option<[f32; 2]>,
) -> (Vec<UiNode>, Vec<UiElement>) {
    let root_id = update.tree.as_ref().map(|t| t.root);
    let hovered_id = hovered_node(update, root_id, pointer);
    let (mut nodes, mut elems) = (Vec::new(), Vec::new());
    for (idx, (id, ak)) in update.nodes.iter().enumerate() {
        if Some(*id) == root_id || ak.is_hidden() {
            continue;
        }
        let Some(b) = ak.bounds() else { continue };
        let rect = [
            b.x0 as f32,
            b.y0 as f32,
            (b.x1 - b.x0) as f32,
            (b.y1 - b.y0) as f32,
        ];
        if rect[2] <= 0.0 || rect[3] <= 0.0 {
            continue;
        }
        let role = map_accesskit_role(ak.role());
        let scroll = match (ak.scroll_x(), ak.scroll_y()) {
            (Some(x), Some(y)) => Some([x as f32, y as f32]),
            (Some(x), None) => Some([x as f32, 0.0]),
            (None, Some(y)) => Some([0.0, y as f32]),
            (None, None) => None,
        };
        let el = UiElement {
            id: format!("egui_{}_{}", role_str(role), idx),
            label: ak
                .label()
                .or_else(|| ak.placeholder())
                .unwrap_or("")
                .to_string(),
            rect,
            enabled: !ak.is_disabled(),
            role: Some(role_str(role).to_string()),
            source: Some("egui_accesskit".to_string()),
            focused: *id == update.focus,
            hovered: hovered_id == Some(*id),
            checked: ak.toggled().map(|t| matches!(t, Toggled::True)),
            value: ak
                .value()
                .map(str::to_string)
                .or_else(|| ak.numeric_value().map(|v| format!("{v}"))),
            tooltip: ak
                .tooltip()
                .or_else(|| ak.description())
                .map(str::to_string),
            scroll,
            actions: ak_actions(ak),
        };
        nodes.push(elem_to_node(el.clone(), role, UiSource::EguiAccessKit));
        elems.push(el);
    }
    (nodes, elems)
}
