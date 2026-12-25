//! 界面语义节点提示发射辅助函数（未启用采集时严格零分配）。

use super::{DrawList, Rect, UiNodeHint, UiRole};

/// 发射按钮语义提示（未启用收集时零分配）。
pub(crate) fn hint_button(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    enabled: bool,
    focused: bool,
    hovered: bool,
    active: bool,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Button, label, rect);
        h.enabled = enabled;
        h.focused = focused;
        h.hovered = hovered;
        h.checked = active.then_some(true);
        if enabled {
            h.actions.push("click".to_string());
        }
        h
    });
}

/// 发射静态文本或状态徽章语义提示（未启用收集时零分配）。
pub(crate) fn hint_label(out: &mut DrawList, rect: Rect, label: &str) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| UiNodeHint::new(UiRole::Label, label, rect));
}

/// 发射页签或分段项语义提示（未启用收集时零分配）。
pub(crate) fn hint_tab(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    active: bool,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Tab, label, rect);
        h.checked = Some(active);
        h.enabled = enabled;
        h.hovered = hovered;
        h.focused = focused;
        if enabled {
            h.actions.push("click".to_string());
        }
        h
    });
}

/// 发射开关语义提示（未启用收集时零分配）。
pub(crate) fn hint_toggle(
    out: &mut DrawList,
    rect: Rect,
    on: bool,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    hint_toggle_labeled(out, rect, "", None, on, enabled, hovered, focused);
}

/// 发射带标签与可选状态文本的开关语义提示（未启用收集时零分配）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn hint_toggle_labeled(
    out: &mut DrawList,
    rect: Rect,
    label: &str,
    value: Option<&str>,
    on: bool,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Toggle, label, rect);
        h.checked = Some(on);
        h.value = value.map(str::to_string);
        h.enabled = enabled;
        h.hovered = hovered;
        h.focused = focused;
        if enabled {
            h.actions.push("click".to_string());
        }
        h
    });
}

/// 发射滑块语义提示（未启用收集时零分配）。
pub(crate) fn hint_slider(
    out: &mut DrawList,
    rect: Rect,
    fraction: f32,
    value_text: &str,
    enabled: bool,
    hovered: bool,
    focused: bool,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Slider, "", rect);
        let pct = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0) * 100.0
        } else {
            0.0
        };
        h.value = Some(if value_text.is_empty() {
            format!("{pct:.0}%")
        } else {
            value_text.to_string()
        });
        h.enabled = enabled;
        h.hovered = hovered;
        h.focused = focused;
        if enabled {
            h.actions.push("set_value".to_string());
        }
        h
    });
}

/// 发射文本输入框语义提示（未启用收集时零分配）。
pub(crate) fn hint_text_input(
    out: &mut DrawList,
    rect: Rect,
    placeholder: &str,
    text: &str,
    hovered: bool,
    focused: bool,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::TextInput, placeholder, rect);
        h.value = Some(text.to_string());
        h.hovered = hovered;
        h.focused = focused;
        h.actions.push("set_text".to_string());
        h
    });
}

/// 发射物品槽位语义提示（未启用收集时零分配）。
pub(crate) fn hint_slot(
    out: &mut DrawList,
    rect: Rect,
    item: Option<(u32, u32)>,
    item_label: Option<&str>,
    hovered: bool,
    mark: bool,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let label = match (item_label, item) {
            (Some(name), _) if !name.is_empty() => name.to_string(),
            (_, Some((id, _))) => format!("item#{id}"),
            _ => String::new(),
        };
        let mut h = UiNodeHint::new(UiRole::Slot, label, rect);
        h.value = item.map(|(_, count)| count.to_string());
        h.hovered = hovered;
        h.checked = mark.then_some(true);
        h.actions.push("click".to_string());
        h
    });
}

/// 发射悬停提示语义节点（未启用收集时零分配）。
pub(crate) fn hint_tooltip(out: &mut DrawList, rect: Rect, lines: &[&str]) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let joined = lines.join("\n");
        let mut h = UiNodeHint::new(UiRole::Tooltip, joined.clone(), rect);
        h.tooltip = Some(joined);
        h
    });
}

/// 仅在已采集且末尾节点角色匹配时更新其标签（默认关闭时零分配）。
pub(crate) fn label_last_hint(
    out: &mut DrawList,
    role: UiRole,
    make_label: impl FnOnce() -> String,
) {
    if let Some(last) = out.semantics.as_mut().and_then(|v| v.last_mut()) {
        if last.role == role {
            last.label = make_label();
        }
    }
}

/// 发射带稳定标识的模态对话框语义节点（须先于内部按钮发射以免遮挡命中校验）。
pub(crate) fn hint_dialog(out: &mut DrawList, id: &str, rect: Rect, label: &str) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Dialog, label, rect);
        h.id = id.to_owned();
        h
    });
}

/// 发射带稳定标识与可选值文本的标签语义节点。
pub(crate) fn hint_label_id(
    out: &mut DrawList,
    id: &str,
    rect: Rect,
    label: &str,
    value: Option<&str>,
) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Label, label, rect);
        h.id = id.to_owned();
        h.value = value.map(str::to_owned);
        h
    });
}

/// 发射带稳定标识的进度条语义节点。
pub(crate) fn hint_progress(out: &mut DrawList, id: &str, rect: Rect, label: &str, value: &str) {
    if !out.wants_semantics() {
        return;
    }
    out.hint(|| {
        let mut h = UiNodeHint::new(UiRole::Progress, label, rect);
        h.id = id.to_owned();
        h.value = Some(value.to_owned());
        h
    });
}

/// 为末尾语义节点设置稳定标识（仅在已采集且角色匹配时生效）。
pub(crate) fn set_last_hint_id(out: &mut DrawList, role: UiRole, id: &str) {
    if let Some(last) = out.semantics.as_mut().and_then(|v| v.last_mut()) {
        if last.role == role {
            last.id = id.to_owned();
        }
    }
}

/// 为从 `start` 开始新发射的语义节点依次赋予稳定标识。
pub(crate) fn set_hint_ids_from(out: &mut DrawList, start: usize, role: UiRole, ids: &[&str]) {
    let Some(hints) = out.semantics.as_mut() else {
        return;
    };
    let mut id_iter = ids.iter();
    for hint in hints.iter_mut().skip(start) {
        if hint.role == role {
            if let Some(id) = id_iter.next() {
                hint.id = (*id).to_owned();
            } else {
                break;
            }
        }
    }
}
