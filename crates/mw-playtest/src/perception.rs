//! 玩家真实感知契约：统一 UI 语义树、自我中心状态、准星目标与相对方位音效线索。

use mw_coord::Coord;
use serde::{Deserialize, Serialize};

/// 语义树节点的采集来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiSource {
    /// 来自自研 `mw-ui` 语义提示。
    MwUi,
    /// 来自外层窗口组件无障碍树。
    EguiAccessKit,
    /// 由多种来源合并后的节点。
    Composite,
}

/// 统一 UI 语义角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiRole {
    /// 顶层窗口。
    Window,
    /// 布局面板或容器。
    Panel,
    /// 静态文本标签。
    Label,
    /// 可点击按钮。
    Button,
    /// 开关或复选框。
    Toggle,
    /// 数值滑块。
    Slider,
    /// 文本输入框。
    TextInput,
    /// 背包或快捷栏槽位。
    Slot,
    /// 列表容器。
    List,
    /// 列表条目。
    ListItem,
    /// 标签页按钮。
    Tab,
    /// 模态对话框。
    Dialog,
    /// 进度条或状态量表。
    Progress,
    /// 悬停提示。
    Tooltip,
    /// 尚未归类的控件角色。
    Unknown,
}

/// 屏幕逻辑像素坐标系下的矩形边界。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UiRect {
    /// 左上角横坐标（逻辑像素）。
    pub x: f32,
    /// 左上角纵坐标（逻辑像素）。
    pub y: f32,
    /// 宽度（逻辑像素）。
    pub w: f32,
    /// 高度（逻辑像素）。
    pub h: f32,
}

/// 统一 UI 与无障碍语义树节点。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiNode {
    /// 在当前界面内稳定的语义标识。
    pub id: String,
    /// 控件角色。
    pub role: UiRole,
    /// 节点来源。
    pub source: UiSource,
    /// 玩家可见名称或无障碍标签。
    pub label: String,
    /// 当前值文本（如输入内容、数量或读数）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// 屏幕逻辑像素包围盒。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<UiRect>,
    /// 是否可交互。
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 当前是否持有焦点。
    #[serde(default)]
    pub focused: bool,
    /// 选中态（仅适用于开关、单选或标签页）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    /// 支持的交互动作名（如 `click`、`scroll`、`set_text`）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
    /// 子节点列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<UiNode>,
}

const fn default_true() -> bool {
    true
}

/// 玩家准星当前命中的世界目标（坐标固定 64 位 [`Coord`]）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrosshairTarget {
    /// 命中方块的世界坐标。
    pub block_pos: [Coord; 3],
    /// 命中面法向相对偏移（局部方向单位向量）。
    pub face: [i32; 3],
    /// 视线命中距离（格）。
    pub distance: f32,
    /// 命中方块标识（若为方块）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    /// 命中实体标识（若为实体）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    /// 是否处于当前玩家可触达距离内。
    #[serde(default)]
    pub in_reach: bool,
}

/// 自我中心玩家感知状态快照（不包含全知世界数据）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EgocentricState {
    /// 对应模拟拍号。
    pub sim_tick: u64,
    /// 玩家世界坐标（浮点格）。
    pub position: [f64; 3],
    /// 玩家脚下所在方块世界坐标（固定 64 位 [`Coord`]）。
    pub block_pos: [Coord; 3],
    /// 水平朝向角（度）。
    pub yaw_deg: f32,
    /// 俯仰角（度）。
    pub pitch_deg: f32,
    /// 是否站在地面上。
    pub grounded: bool,
    /// 是否处于流体中。
    #[serde(default)]
    pub in_fluid: bool,
    /// 是否处于蹲伏状态。
    #[serde(default)]
    pub crouching: bool,
    /// 当前生命值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<f32>,
    /// 最大生命值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_health: Option<f32>,
    /// 当前饱食度。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunger: Option<f32>,
    /// 准星当前命中目标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crosshair: Option<CrosshairTarget>,
    /// 当前打开的界面名称（无覆盖界面时为 `None`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_screen: Option<String>,
    /// 当前选中的快捷栏槽位序号。
    #[serde(default)]
    pub hotbar_slot: u8,
    /// 当前手持物品标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_item: Option<String>,
    /// 鼠标指针是否处于锁定视角模式。
    #[serde(default)]
    pub pointer_locked: bool,
}

/// 音效距离分档（避免向玩家代理暴露精确世界坐标）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioDistanceBand {
    /// 近距离。
    Near,
    /// 中距离。
    Mid,
    /// 远距离。
    Far,
    /// 超出有效听觉范围。
    OutOfRange,
}

/// 音频输出频道。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioChannel {
    /// 通用世界音效。
    Sfx,
    /// 界面交互音效。
    Ui,
    /// 环境底噪。
    Ambience,
    /// 背景音乐。
    Music,
    /// 语音或提示音。
    Voice,
    /// 系统频道。
    System,
}

/// 面向玩家代理的相对方位音效线索。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioCue {
    /// 递增事件序号。
    pub seq: u64,
    /// 发生时的模拟拍号。
    pub sim_tick: u64,
    /// 音效事件标识。
    pub cue_id: String,
    /// 所属频道。
    pub channel: AudioChannel,
    /// 相对听者朝向的水平方位角（度，`-180.0..=180.0`，`0` 为正前方）。
    pub azimuth_deg: f32,
    /// 距离分档。
    pub distance_band: AudioDistanceBand,
    /// 归一化响度增益（`0.0..=1.0` 常见范围）。
    pub gain: f32,
    /// 是否处于静音状态。
    #[serde(default)]
    pub muted: bool,
    /// 是否被障碍物遮挡。
    #[serde(default)]
    pub occluded: bool,
    /// 是否因通道限额或队列满而被丢弃。
    #[serde(default)]
    pub dropped: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_coord::coord3;

    #[test]
    fn large_world_coords_roundtrip_in_egocentric_state() {
        let far: Coord = 50_000_000_000;
        let state = EgocentricState {
            sim_tick: 120,
            position: [far as f64 + 0.5, 64.0, -0.5],
            block_pos: [far, 64, -1],
            yaw_deg: 90.0,
            pitch_deg: -15.0,
            grounded: true,
            in_fluid: false,
            crouching: false,
            health: Some(20.0),
            max_health: Some(20.0),
            hunger: Some(18.0),
            crosshair: Some(CrosshairTarget {
                block_pos: [far + 2, 64, -1],
                face: [-1, 0, 0],
                distance: 2.0,
                block_id: Some("base:stone".to_string()),
                entity_id: None,
                in_reach: true,
            }),
            active_screen: None,
            hotbar_slot: 0,
            held_item: None,
            pointer_locked: true,
        };
        let raw = serde_json::to_string(&state).unwrap();
        let decoded: EgocentricState = serde_json::from_str(&raw).unwrap();
        assert_eq!(decoded, state);
        assert_eq!(decoded.block_pos[0], far);
        assert_eq!(coord3([0, 64, 0])[1], 64);
    }

    #[test]
    fn audio_cue_flags_roundtrip() {
        let cue = AudioCue {
            seq: 7,
            sim_tick: 42,
            cue_id: "sfx.step".to_string(),
            channel: AudioChannel::Sfx,
            azimuth_deg: -45.0,
            distance_band: AudioDistanceBand::Near,
            gain: 0.65,
            muted: false,
            occluded: true,
            dropped: false,
        };
        let raw = serde_json::to_string(&cue).unwrap();
        let decoded: AudioCue = serde_json::from_str(&raw).unwrap();
        assert_eq!(decoded, cue);
    }
}
