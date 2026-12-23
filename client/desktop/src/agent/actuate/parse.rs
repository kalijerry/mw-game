//! 受限操作原语参数解析与校验（纯函数）：`look_delta`、`hold`、`widget_act`、`drag`。

use crate::agent::keys::parse_key;
use crate::agent::parse_input::{MouseAction, MouseReq, PressAction};
use crate::agent::ui_scan::UiElement;
use mw_playtest::{DragButton, DragOp, HoldInput, LookDelta, WidgetAction, WidgetActionKind};
use mw_ui::Action as UiBind;
use serde_json::Value;
use winit::event::MouseButton;

/// 真实玩家最大水平/俯仰角速度上限（度/秒）。
pub const MAX_LOOK_SPEED_DEG_PER_SEC: f32 = 360.0;
/// 单次 `agent.look_delta` 最大角度跨度（度）。
pub const MAX_LOOK_DELTA_DEG: f32 = 180.0;
/// 单次 `agent.look_delta` 最大平滑时长（毫秒）。
pub const MAX_LOOK_DURATION_MS: u32 = 5_000;
/// 单次 `agent.hold` 最大持续时长（毫秒）。
pub const MAX_HOLD_MS: u32 = 10_000;
/// 单次 `agent.hold` 最大持续 tick 数（20 Hz = 50ms/tick）。
pub const MAX_HOLD_TICKS: u32 = 200;
/// 单次 `agent.drag` 最大持续时长（毫秒）。
pub const MAX_DRAG_DURATION_MS: u32 = 5_000;
/// 单次 `agent.drag` 最大屏幕逻辑像素距离。
pub const MAX_DRAG_DISTANCE_PX: f32 = 4_000.0;

/// 解析并裁剪 `agent.look_delta` 请求，确保严格服从人类角速度上限。
pub fn parse_look_delta(req: &Value) -> Result<(LookDelta, f32, u32, bool), String> {
    let dyaw = req
        .get("dyaw_deg")
        .or_else(|| req.get("dyaw"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    let dpitch = req
        .get("dpitch_deg")
        .or_else(|| req.get("dpitch"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0) as f32;
    if !dyaw.is_finite() || !dpitch.is_finite() {
        return Err("dyaw_deg/dpitch_deg 必须是有限数值".into());
    }
    let raw_speed = req
        .get("max_speed_deg_per_sec")
        .and_then(Value::as_f64)
        .map(|v| v as f32);
    if raw_speed.is_some_and(|s| !s.is_finite() || s <= 0.0) {
        return Err("max_speed_deg_per_sec 必须是正有限数值".into());
    }
    let speed = raw_speed
        .unwrap_or(MAX_LOOK_SPEED_DEG_PER_SEC)
        .min(MAX_LOOK_SPEED_DEG_PER_SEC);
    let was_capped = dyaw.abs() > MAX_LOOK_DELTA_DEG
        || dpitch.abs() > MAX_LOOK_DELTA_DEG
        || raw_speed.is_some_and(|s| s > MAX_LOOK_SPEED_DEG_PER_SEC);
    let delta = LookDelta {
        dyaw_deg: dyaw.clamp(-MAX_LOOK_DELTA_DEG, MAX_LOOK_DELTA_DEG),
        dpitch_deg: dpitch.clamp(-MAX_LOOK_DELTA_DEG, MAX_LOOK_DELTA_DEG),
        max_speed_deg_per_sec: Some(speed),
        duration_ms: req
            .get("duration_ms")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(u64::from(MAX_LOOK_DURATION_MS)) as u32,
    };
    let max_mag = delta.dyaw_deg.abs().max(delta.dpitch_deg.abs());
    let min_ms = if max_mag > 0.0 {
        ((max_mag / speed) * 1000.0).ceil() as u32
    } else {
        0
    };
    let effective_ms = delta.duration_ms.max(min_ms).min(MAX_LOOK_DURATION_MS);
    Ok((
        delta,
        speed,
        effective_ms,
        was_capped || delta.duration_ms < min_ms,
    ))
}

/// 解析并校验 `agent.hold` 请求（支持 `duration_ms` 或 `ticks`）。
pub fn parse_hold(req: &Value) -> Result<(HoldInput, UiBind), String> {
    let action = req
        .get("action")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("缺少 action 字符串参数")?
        .to_ascii_lowercase();
    let bind = match action.as_str() {
        "forward" | "w" => UiBind::Forward,
        "back" | "s" => UiBind::Back,
        "left" | "a" => UiBind::Left,
        "right" | "d" => UiBind::Right,
        "jump" => UiBind::Jump,
        "sneak" | "crouch" => UiBind::Sneak,
        "sprint" => UiBind::Sprint,
        "attack" | "primary" => UiBind::Attack,
        "use" | "secondary" => UiBind::Use,
        "pick" => UiBind::PickBlock,
        other => return Err(format!("不支持的 hold 动作：{other}")),
    };
    let duration_ms = if let Some(ticks) = req.get("ticks").and_then(Value::as_u64) {
        if ticks == 0 || ticks > u64::from(MAX_HOLD_TICKS) {
            return Err(format!("ticks 必须在 1..={MAX_HOLD_TICKS} 之间"));
        }
        (ticks * 50) as u32
    } else {
        let ms = req
            .get("duration_ms")
            .and_then(Value::as_u64)
            .ok_or("需要提供 duration_ms 或 ticks")?;
        if ms == 0 || ms > u64::from(MAX_HOLD_MS) {
            return Err(format!("duration_ms 必须在 1..={MAX_HOLD_MS} 之间"));
        }
        ms as u32
    };
    let release = req.get("release").and_then(Value::as_bool).unwrap_or(true);
    Ok((
        HoldInput {
            action,
            duration_ms,
            release,
        },
        bind,
    ))
}

/// 判断中心点是否被后续绘制的控件矩形遮挡。
pub fn is_occluded(later: &[UiElement], x: f32, y: f32) -> bool {
    later.iter().any(|el| {
        let [rx, ry, rw, rh] = el.rect;
        rw > 0.0 && rh > 0.0 && x >= rx && x <= rx + rw && y >= ry && y <= ry + rh
    })
}

/// 解析 `agent.widget_act` 并按 `UiElement` 快照检查启用态与遮挡。
pub fn resolve_widget_action(
    elements: &[UiElement],
    req: &Value,
) -> Result<(WidgetAction, [f32; 2]), String> {
    let action: WidgetAction =
        serde_json::from_value(req.clone()).map_err(|e| format!("widget_act 参数无效：{e}"))?;
    let idx = elements
        .iter()
        .position(|e| e.id == action.target_id)
        .ok_or_else(|| format!("未找到界面控件：{}", action.target_id))?;
    let target = &elements[idx];
    if !target.enabled {
        return Err(format!("控件 {} 已禁用，拒绝操作", target.id));
    }
    let [x, y, w, h] = target.rect;
    let pt = [x + w * 0.5, y + h * 0.5];
    if is_occluded(&elements[idx + 1..], pt[0], pt[1]) {
        return Err(format!("控件 {} 被其他界面元素遮挡，拒绝操作", target.id));
    }
    Ok((action, pt))
}

/// 解析并校验 `agent.drag` 请求。
pub fn resolve_drag(
    elements: &[UiElement],
    req: &Value,
) -> Result<(DragOp, [f32; 2], [f32; 2]), String> {
    let op: DragOp =
        serde_json::from_value(req.clone()).map_err(|e| format!("drag 参数无效：{e}"))?;
    if op.duration_ms > MAX_DRAG_DURATION_MS {
        return Err(format!("drag duration_ms 不能超过 {MAX_DRAG_DURATION_MS}"));
    }
    let pick = |id: &str, explicit: Option<[f32; 2]>, check: bool| -> Result<[f32; 2], String> {
        if let Some([x, y]) = explicit {
            return (x.is_finite() && y.is_finite())
                .then_some([x, y])
                .ok_or_else(|| "drag 坐标必须是有限数值".into());
        }
        let idx = elements
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| format!("未找到拖拽控件：{id}"))?;
        let el = &elements[idx];
        if check && !el.enabled {
            return Err(format!("拖拽起点控件 {id} 已禁用"));
        }
        let [rx, ry, rw, rh] = el.rect;
        let pt = [rx + rw * 0.5, ry + rh * 0.5];
        if check && is_occluded(&elements[idx + 1..], pt[0], pt[1]) {
            return Err(format!("拖拽起点控件 {id} 被遮挡"));
        }
        Ok(pt)
    };
    let from = pick(&op.from_id, op.from_pos, true)?;
    let to = pick(&op.to_id, op.to_pos, false)?;
    let dist = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
    if dist > MAX_DRAG_DISTANCE_PX {
        return Err(format!(
            "drag 距离 {dist:.1} 超过上限 {MAX_DRAG_DISTANCE_PX}"
        ));
    }
    Ok((op, from, to))
}

/// 将 [`DragButton`] 映射到 `winit` 与 `egui` 按钮。
pub fn map_drag_button(button: DragButton) -> (MouseButton, egui::PointerButton) {
    match button {
        DragButton::Primary => (MouseButton::Left, egui::PointerButton::Primary),
        DragButton::Secondary => (MouseButton::Right, egui::PointerButton::Secondary),
        DragButton::Middle => (MouseButton::Middle, egui::PointerButton::Middle),
    }
}

/// 把语义控件动作转为可注入的鼠标请求序列。
pub fn widget_mouse_requests(action: &WidgetAction, pos: [f32; 2]) -> Vec<MouseReq> {
    let mk = |a, b, eb, scroll| MouseReq {
        x: pos[0],
        y: pos[1],
        button: (b, eb),
        action: a,
        scroll,
    };
    match action.kind {
        WidgetActionKind::Click
        | WidgetActionKind::Toggle
        | WidgetActionKind::Focus
        | WidgetActionKind::SetSlider => {
            vec![mk(
                MouseAction::Click,
                MouseButton::Left,
                egui::PointerButton::Primary,
                0.0,
            )]
        }
        WidgetActionKind::DoubleClick => vec![
            mk(
                MouseAction::Click,
                MouseButton::Left,
                egui::PointerButton::Primary,
                0.0,
            ),
            mk(
                MouseAction::Click,
                MouseButton::Left,
                egui::PointerButton::Primary,
                0.0,
            ),
        ],
        WidgetActionKind::RightClick => vec![mk(
            MouseAction::Click,
            MouseButton::Right,
            egui::PointerButton::Secondary,
            0.0,
        )],
        WidgetActionKind::Scroll => vec![mk(
            MouseAction::Move,
            MouseButton::Left,
            egui::PointerButton::Primary,
            action.scroll_delta.map(|d| d[1]).unwrap_or(-1.0),
        )],
        WidgetActionKind::SetText | WidgetActionKind::KeyPress => Vec::new(),
    }
}

/// 解析 `WidgetActionKind::KeyPress` 的按键。
pub fn parse_widget_key(
    action: &WidgetAction,
) -> Result<(crate::agent::keys::ParsedKey, PressAction), String> {
    Ok((
        parse_key(action.text.as_deref().ok_or("KeyPress 需要 text 按键名")?)?,
        PressAction::Press,
    ))
}
