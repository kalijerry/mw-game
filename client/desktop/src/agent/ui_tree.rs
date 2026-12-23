//! 统一 UI 与无障碍语义树：合并 `mw-ui` 语义提示与 `egui` `AccessKit` 节点树。
//!
//! 仅在启用代理（`--agent` / `MW_AGENT=1`）时激活语义提示与 `egui` `AccessKit` 插件；
//! 对外输出统一的 [`mw_playtest::UiNode`] 列表，并为 `agent.ui` 提供兼容的增量元素。

mod accesskit;
#[cfg(test)]
mod tests;

pub use accesskit::parse_accesskit_update;

use crate::agent::ui_scan::{self, UiElement};
use mw_playtest::{UiNode, UiRect, UiRole, UiSource};
use mw_ui::draw::{UiNodeHint, UiRole as HintRole};
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct UiTreeStore {
    mw_nodes: Vec<UiNode>,
    egui_nodes: Vec<UiNode>,
    egui_elems: Vec<UiElement>,
}

static TREE_STORE: OnceLock<Mutex<UiTreeStore>> = OnceLock::new();

fn store() -> &'static Mutex<UiTreeStore> {
    TREE_STORE.get_or_init(|| Mutex::new(UiTreeStore::default()))
}

struct AccessKitTapPlugin {
    pointer: Option<[f32; 2]>,
}

impl egui::Plugin for AccessKitTapPlugin {
    fn debug_name(&self) -> &'static str {
        "mw-agent-ui-tree"
    }

    fn setup(&mut self, ctx: &egui::Context) {
        ctx.enable_accesskit();
    }

    fn input_hook(&mut self, input: &mut egui::RawInput) {
        for ev in &input.events {
            match ev {
                egui::Event::PointerMoved(p) => self.pointer = Some([p.x, p.y]),
                egui::Event::PointerGone => self.pointer = None,
                _ => {}
            }
        }
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        if crate::agent::active() {
            if let Some(update) = output.platform_output.accesskit_update.as_ref() {
                record_accesskit(update, self.pointer);
            }
        }
    }
}

fn ensure_tap(ctx: &egui::Context) {
    if ctx.plugin_opt::<AccessKitTapPlugin>().is_none() {
        ctx.add_plugin(AccessKitTapPlugin { pointer: None });
    }
}

/// 在每帧绘制 `mw-ui` 前准备语义提示开关并幂等挂接 `egui` `AccessKit` 采集插件。
pub fn prepare_frame(ctx: &egui::Context, list: &mut mw_ui::DrawList) {
    let on = crate::agent::active();
    mw_ui::draw::set_semantics_enabled(on);
    list.set_collect_semantics(on);
    if on {
        ensure_tap(ctx);
    }
}

/// 从 `mw-ui` 绘制列表记录统一语义节点（未启用代理时为空操作）。
pub fn record_draw_list(list: &mw_ui::DrawList, scale: f32) {
    if !crate::agent::active() {
        return;
    }
    mw_ui::draw::set_semantics_enabled(true);
    let nodes = nodes_from_draw_list(list, scale);
    if let Ok(mut s) = store().lock() {
        s.mw_nodes = nodes;
    }
}

/// 加载页绘制包装：记录语义节点并委托给 [`mw_uipaint::paint_with_skin`]。
pub fn paint_loading(
    painter: &egui::Painter,
    list: &mw_ui::DrawList,
    scale: f32,
    offset: egui::Vec2,
    icons: &dyn mw_uipaint::IconSource,
    skin: Option<&mw_uipaint::GuiSkin>,
) {
    if crate::agent::active() {
        mw_ui::draw::set_semantics_enabled(true);
        ensure_tap(painter.ctx());
        record_draw_list(list, scale);
        crate::agent::set_ui_snapshot(list, scale);
    }
    mw_uipaint::paint_with_skin(painter, list, scale, offset, icons, skin);
}

/// 解析并缓存一帧 `egui` `AccessKit` 增量树更新。
pub fn record_accesskit(update: &egui::accesskit::TreeUpdate, pointer: Option<[f32; 2]>) {
    let (nodes, elems) = parse_accesskit_update(update, pointer);
    if let Ok(mut s) = store().lock() {
        s.egui_nodes = nodes;
        s.egui_elems = elems;
    }
}

/// 返回当前合并后的完整 [`UiNode`] 语义树（`mw-ui` 与 `egui`）。
pub fn snapshot_nodes() -> Vec<UiNode> {
    let Ok(s) = store().lock() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(s.mw_nodes.len() + s.egui_nodes.len());
    out.extend(s.mw_nodes.iter().cloned());
    out.extend(s.egui_nodes.iter().cloned());
    out
}

/// 返回当前缓存的 `egui` 节点兼容视图，供 [`ui_scan::scan`] 合并进 `agent.ui`。
pub fn egui_elements() -> Vec<UiElement> {
    store()
        .lock()
        .map(|s| s.egui_elems.clone())
        .unwrap_or_default()
}

/// 清空缓存的 `egui` 节点（主要用于测试隔离）。
#[cfg(test)]
pub fn clear_egui() {
    if let Ok(mut s) = store().lock() {
        s.egui_nodes.clear();
        s.egui_elems.clear();
    }
}

/// 把 `mw-ui` 语义提示角色映射到统一 [`UiRole`]。
pub fn map_hint_role(role: HintRole) -> UiRole {
    match role {
        HintRole::Window => UiRole::Window,
        HintRole::Panel => UiRole::Panel,
        HintRole::Label => UiRole::Label,
        HintRole::Button => UiRole::Button,
        HintRole::Toggle => UiRole::Toggle,
        HintRole::Slider => UiRole::Slider,
        HintRole::TextInput => UiRole::TextInput,
        HintRole::Slot => UiRole::Slot,
        HintRole::List => UiRole::List,
        HintRole::ListItem => UiRole::ListItem,
        HintRole::Tab => UiRole::Tab,
        HintRole::Dialog => UiRole::Dialog,
        HintRole::Progress => UiRole::Progress,
        HintRole::Tooltip => UiRole::Tooltip,
        HintRole::Unknown => UiRole::Unknown,
    }
}

pub(crate) fn role_str(role: UiRole) -> &'static str {
    match role {
        UiRole::Window => "window",
        UiRole::Panel => "panel",
        UiRole::Label => "label",
        UiRole::Button => "button",
        UiRole::Toggle => "toggle",
        UiRole::Slider => "slider",
        UiRole::TextInput => "text_input",
        UiRole::Slot => "slot",
        UiRole::List => "list",
        UiRole::ListItem => "list_item",
        UiRole::Tab => "tab",
        UiRole::Dialog => "dialog",
        UiRole::Progress => "progress",
        UiRole::Tooltip => "tooltip",
        UiRole::Unknown => "unknown",
    }
}

pub(crate) fn hint_to_element(h: &UiNodeHint, idx: usize, scale: f32) -> UiElement {
    let role = role_str(map_hint_role(h.role));
    let id = if h.id.is_empty() {
        format!("{role}_{idx}")
    } else {
        h.id.clone()
    };
    UiElement {
        id,
        label: h.label.clone(),
        rect: [
            h.rect.x * scale,
            h.rect.y * scale,
            h.rect.w * scale,
            h.rect.h * scale,
        ],
        enabled: h.enabled,
        role: Some(role.to_string()),
        source: Some("mw_ui".to_string()),
        focused: h.focused,
        hovered: h.hovered,
        checked: h.checked,
        value: h.value.clone(),
        tooltip: h.tooltip.clone(),
        scroll: h.scroll,
        actions: h.actions.clone(),
    }
}

pub(crate) fn elem_to_node(el: UiElement, role: UiRole, source: UiSource) -> UiNode {
    UiNode {
        id: el.id,
        role,
        source,
        label: el.label,
        value: el.value,
        bounds: Some(UiRect {
            x: el.rect[0],
            y: el.rect[1],
            w: el.rect[2],
            h: el.rect[3],
        }),
        enabled: el.enabled,
        focused: el.focused,
        checked: el.checked,
        actions: el.actions,
        children: Vec::new(),
    }
}

/// 将 `mw-ui` `DrawList` 中的语义提示转为 [`UiNode`] 列表。
pub fn nodes_from_draw_list(list: &mw_ui::DrawList, scale: f32) -> Vec<UiNode> {
    let s = if scale > 0.0 && scale.is_finite() {
        scale
    } else {
        1.0
    };
    if !list.hints().is_empty() {
        return list
            .hints()
            .iter()
            .enumerate()
            .map(|(i, h)| {
                elem_to_node(
                    hint_to_element(h, i, s),
                    map_hint_role(h.role),
                    UiSource::MwUi,
                )
            })
            .collect();
    }
    ui_scan::scan_mw_ui(list, s)
        .into_iter()
        .map(|el| {
            let role = if el.role.as_deref() == Some("slot") {
                UiRole::Slot
            } else {
                UiRole::Button
            };
            elem_to_node(el, role, UiSource::MwUi)
        })
        .collect()
}
