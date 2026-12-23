//! 玩家受限操作原语契约：限速视角增量、持续按键输入、控件动作与拖拽操作。

use serde::{Deserialize, Serialize};

/// 限速视角旋转增量。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LookDelta {
    /// 水平转向增量（度）。
    pub dyaw_deg: f32,
    /// 俯仰角增量（度）。
    pub dpitch_deg: f32,
    /// 可选角速度上限（度/秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_speed_deg_per_sec: Option<f32>,
    /// 期望平滑完成时长（毫秒，0 表示单步应用）。
    #[serde(default)]
    pub duration_ms: u32,
}

impl LookDelta {
    /// 将单步旋转幅度限制在 `[-max_abs_deg, max_abs_deg]` 内。
    pub fn clamped(&self, max_abs_deg: f32) -> Self {
        let cap = max_abs_deg.max(0.0);
        Self {
            dyaw_deg: self.dyaw_deg.clamp(-cap, cap),
            dpitch_deg: self.dpitch_deg.clamp(-cap, cap),
            max_speed_deg_per_sec: self.max_speed_deg_per_sec,
            duration_ms: self.duration_ms,
        }
    }
}

/// 持续输入或按键保持操作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldInput {
    /// 动作或按键名（如 `forward`、`jump`、`primary`、`secondary`）。
    pub action: String,
    /// 按住时长（毫秒）。
    pub duration_ms: u32,
    /// 是否在操作结束后立即显式释放。
    #[serde(default = "default_release")]
    pub release: bool,
}

const fn default_release() -> bool {
    true
}

/// 面向语义 UI 节点的交互动作类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetActionKind {
    /// 左键单击。
    Click,
    /// 双击。
    DoubleClick,
    /// 右键单击。
    RightClick,
    /// 获取焦点。
    Focus,
    /// 写入文本。
    SetText,
    /// 切换开关状态。
    Toggle,
    /// 设置滑块数值。
    SetSlider,
    /// 滚动内容。
    Scroll,
    /// 发送按键。
    KeyPress,
}

/// 面向语义 UI 节点的交互操作。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetAction {
    /// 目标语义节点标识（对应 [`crate::perception::UiNode::id`]）。
    pub target_id: String,
    /// 动作类型。
    pub kind: WidgetActionKind,
    /// 文本参数（用于 `SetText` 或 `KeyPress`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 数值参数（用于 `SetSlider`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f32>,
    /// 滚动增量 `[dx, dy]`（用于 `Scroll`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_delta: Option<[f32; 2]>,
}

/// 拖拽所使用的鼠标按键。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DragButton {
    /// 主键（通常为左键）。
    #[default]
    Primary,
    /// 次键（通常为右键）。
    Secondary,
    /// 中键。
    Middle,
}

/// 拖拽操作描述（例如槽位移动或滑条拖曳）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DragOp {
    /// 起点语义节点标识。
    pub from_id: String,
    /// 终点语义节点标识。
    pub to_id: String,
    /// 可选起点逻辑像素坐标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_pos: Option<[f32; 2]>,
    /// 可选终点逻辑像素坐标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_pos: Option<[f32; 2]>,
    /// 可选搬运数量（槽位拖拽场景）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// 拖拽持续时长（毫秒）。
    #[serde(default)]
    pub duration_ms: u32,
    /// 使用的按键。
    #[serde(default)]
    pub button: DragButton,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_delta_clamp_and_drag_roundtrip() {
        let clamped = LookDelta {
            dyaw_deg: 180.0,
            dpitch_deg: -120.0,
            max_speed_deg_per_sec: Some(90.0),
            duration_ms: 200,
        }
        .clamped(45.0);
        assert_eq!(clamped.dyaw_deg, 45.0);
        assert_eq!(clamped.dpitch_deg, -45.0);

        let drag = DragOp {
            from_id: "slot.0".to_string(),
            to_id: "slot.3".to_string(),
            from_pos: None,
            to_pos: None,
            count: Some(8),
            duration_ms: 120,
            button: DragButton::Primary,
        };
        let decoded: DragOp = serde_json::from_str(&serde_json::to_string(&drag).unwrap()).unwrap();
        assert_eq!(decoded, drag);
    }
}
