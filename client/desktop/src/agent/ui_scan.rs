//! 提取可见可交互界面元素的标签、语义属性与逻辑像素矩形。
//!
//! 优先读取 `mw-ui` 的可选语义节点提示（[`DrawList::hints`]），未发射提示时回退到启发式绘制扫描，
//! 并在末尾合并来自 `egui` `AccessKit` 的叠加面板节点（聊天、地图、弹窗等），保持 `agent.ui` 兼容。

use crate::agent::ui_tree;
use mw_ui::draw::{DrawCmd, DrawList, Rect};
use serde_json::{json, Value};
mod is_enabled_color_ops;
use is_enabled_color_ops::is_enabled_color;

/// 提取到的界面元素（兼容原有 `agent.ui` JSON 字段并附加统一语义属性）。
#[derive(Clone, Debug, PartialEq)]
pub struct UiElement {
    /// 元素标识（同一帧内唯一）。
    pub id: String,
    /// 可见文字标签（物品槽可能为空或为物品编号）。
    pub label: String,
    /// 窗口逻辑像素矩形 `[x, y, w, h]`，与 `agent.mouse` 同一坐标系。
    pub rect: [f32; 4],
    /// 是否可交互。
    pub enabled: bool,
    /// 统一语义角色（如 `button`、`slot`、`tab`、`text_input`）。
    pub role: Option<String>,
    /// 采集来源（`mw_ui` 或 `egui_accesskit`）。
    pub source: Option<String>,
    /// 当前是否持有焦点。
    pub focused: bool,
    /// 指针是否悬停。
    pub hovered: bool,
    /// 选中/开关态。
    pub checked: Option<bool>,
    /// 当前值文本（输入内容、滑块读数、槽位数量等）。
    pub value: Option<String>,
    /// 悬停提示文本。
    pub tooltip: Option<String>,
    /// 当前滚动偏移 `[x, y]`。
    pub scroll: Option<[f32; 2]>,
    /// 支持的动作名列表。
    pub actions: Vec<String>,
}

impl UiElement {
    /// 转为兼容原有 `agent.ui` 字段的 JSON 对象。
    pub fn to_json(&self) -> Value {
        let mut obj = json!({
            "id": self.id,
            "label": self.label,
            "rect": self.rect,
            "enabled": self.enabled,
            "focused": self.focused,
            "hovered": self.hovered,
        });
        if let Some(m) = obj.as_object_mut() {
            let opt_str = [
                ("role", &self.role),
                ("source", &self.source),
                ("value", &self.value),
                ("tooltip", &self.tooltip),
            ];
            for (k, v) in opt_str {
                if let Some(s) = v {
                    m.insert(k.into(), json!(s));
                }
            }
            if let Some(c) = self.checked {
                m.insert("checked".into(), json!(c));
            }
            if let Some(s) = self.scroll {
                m.insert("scroll".into(), json!(s));
            }
            if !self.actions.is_empty() {
                m.insert("actions".into(), json!(self.actions));
            }
        }
        obj
    }
}

fn is_box_candidate(r: Rect) -> bool {
    r.w >= 18.0 && r.h >= 16.0 && r.w <= 640.0 && r.h <= 120.0
}

fn find_box(boxes: &[Rect], x: f32, y: f32) -> Option<Rect> {
    boxes
        .iter()
        .rev()
        .copied()
        .find(|r| r.contains(x, y + 4.0) || r.contains(x, y))
}

fn fallback_elem(
    id: String,
    label: String,
    rect: [f32; 4],
    role: &str,
    enabled: bool,
) -> UiElement {
    UiElement {
        id,
        label,
        rect,
        enabled,
        role: Some(role.to_string()),
        source: Some("mw_ui".to_string()),
        focused: false,
        hovered: false,
        checked: None,
        value: None,
        tooltip: None,
        scroll: None,
        actions: if enabled {
            vec!["click".to_string()]
        } else {
            Vec::new()
        },
    }
}

/// 扫描 `mw-ui` 绘制列表并合并缓存的 `egui` `AccessKit` 节点。
pub fn scan(list: &DrawList, scale: f32) -> Vec<UiElement> {
    let mut out = scan_mw_ui(list, scale);
    out.extend(ui_tree::egui_elements());
    out
}

/// 仅扫描 `mw-ui` 绘制列表（优先使用语义提示，未发射提示时回退启发式扫描）。
pub fn scan_mw_ui(list: &DrawList, scale: f32) -> Vec<UiElement> {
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
            .map(|(i, h)| ui_tree::hint_to_element(h, i, s))
            .collect();
    }
    let (mut boxes, mut out, mut seen) = (
        Vec::<Rect>::new(),
        Vec::<UiElement>::new(),
        Vec::<[i32; 4]>::new(),
    );
    for cmd in &list.cmds {
        match cmd {
            DrawCmd::Fill { rect, .. } | DrawCmd::Frame { rect, .. } => {
                if is_box_candidate(*rect) {
                    boxes.push(*rect);
                }
            }
            DrawCmd::Text {
                x, y, text, color, ..
            } => {
                let label = text.trim();
                let Some(r) = (!label.is_empty())
                    .then(|| find_box(&boxes, *x, *y))
                    .flatten()
                else {
                    continue;
                };
                if r.w < 42.0 && label.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                let key = [
                    (r.x * 10.0) as i32,
                    (r.y * 10.0) as i32,
                    (r.w * 10.0) as i32,
                    (r.h * 10.0) as i32,
                ];
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                out.push(fallback_elem(
                    format!("btn_{}", out.len()),
                    label.to_string(),
                    [r.x * s, r.y * s, r.w * s, r.h * s],
                    "button",
                    is_enabled_color(*color),
                ));
            }
            DrawCmd::Item { rect: r, item, .. } => {
                let key = [
                    (r.x * 10.0) as i32,
                    (r.y * 10.0) as i32,
                    (r.w * 10.0) as i32,
                    (r.h * 10.0) as i32,
                ];
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                out.push(fallback_elem(
                    format!("slot_{}", out.len()),
                    format!("item#{}", item.0),
                    [r.x * s, r.y * s, r.w * s, r.h * s],
                    "slot",
                    true,
                ));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests;
