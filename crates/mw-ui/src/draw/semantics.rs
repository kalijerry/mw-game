//! 可选的界面语义节点旁路表：供无障碍与试玩代理读取，默认关闭且零堆分配。

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

use super::Rect;

static SEMANTICS_ENABLED: AtomicBool = AtomicBool::new(false);

/// 启用或关闭全局默认语义提示采集（默认关闭以保持零分配）。
pub fn set_semantics_enabled(enabled: bool) {
    SEMANTICS_ENABLED.store(enabled, Ordering::Relaxed);
}

/// 查询全局默认语义提示采集开关状态。
pub fn semantics_enabled() -> bool {
    SEMANTICS_ENABLED.load(Ordering::Relaxed)
}

/// 渲染无关的界面语义角色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    /// 背包或容器槽位。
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
    #[default]
    Unknown,
}

/// 随 [`super::DrawList`] 一并记录的可选语义节点提示（窗口逻辑缩放前坐标）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiNodeHint {
    /// 在当前界面内稳定的可选语义标识。
    #[serde(default)]
    pub id: String,
    /// 语义角色。
    pub role: UiRole,
    /// 可见名称或标签。
    pub label: String,
    /// 控件包围盒（`DrawList` 逻辑坐标）。
    pub rect: Rect,
    /// 是否可交互。
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 是否持有键盘或手柄焦点。
    #[serde(default)]
    pub focused: bool,
    /// 指针是否悬停。
    #[serde(default)]
    pub hovered: bool,
    /// 开关、页签或选定态。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    /// 当前值文本（输入内容、滑块读数或堆叠数量）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// 关联提示文本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    /// 当前滚动偏移 `[x, y]`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll: Option<[f32; 2]>,
    /// 支持的交互动作名列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<String>,
}

const fn default_true() -> bool {
    true
}

impl UiNodeHint {
    /// 构造带默认值的基础语义节点提示。
    pub fn new(role: UiRole, label: impl Into<String>, rect: Rect) -> Self {
        Self {
            id: String::new(),
            role,
            label: label.into(),
            rect,
            enabled: true,
            focused: false,
            hovered: false,
            checked: None,
            value: None,
            tooltip: None,
            scroll: None,
            actions: Vec::new(),
        }
    }
}
