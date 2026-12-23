//! 绘制原语的纯数据几何与样式定义：圆角、渐变方向、柔边阴影、字体样式与语义图标。
//!
//! 所有类型均为渲染后端无关的纯数据，可直接由下游转译为 `egui::Primitive::Mesh`。

use serde::{Deserialize, Serialize};

/// 矩形四角圆角半径（逻辑像素），顺序为左上、右上、右下、左下。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Corners {
    /// 左上圆角半径。
    pub tl: f32,
    /// 右上圆角半径。
    pub tr: f32,
    /// 右下圆角半径。
    pub br: f32,
    /// 左下圆角半径。
    pub bl: f32,
}

impl Corners {
    /// 零圆角（`R0 = 0`）。
    pub const ZERO: Self = Self::all(0.0);

    /// 构造四角相同的圆角配置。
    pub const fn all(radius: f32) -> Self {
        Self {
            tl: radius,
            tr: radius,
            br: radius,
            bl: radius,
        }
    }

    /// 仅顶部两角圆角（常用于水平页签）。
    pub const fn top(radius: f32) -> Self {
        Self {
            tl: radius,
            tr: radius,
            br: 0.0,
            bl: 0.0,
        }
    }

    /// 仅底部两角圆角。
    pub const fn bottom(radius: f32) -> Self {
        Self {
            tl: 0.0,
            tr: 0.0,
            br: radius,
            bl: radius,
        }
    }

    /// 仅左侧两角圆角。
    pub const fn left(radius: f32) -> Self {
        Self {
            tl: radius,
            tr: 0.0,
            br: 0.0,
            bl: radius,
        }
    }

    /// 仅右侧两角圆角。
    pub const fn right(radius: f32) -> Self {
        Self {
            tl: 0.0,
            tr: radius,
            br: radius,
            bl: 0.0,
        }
    }
}

/// 线性渐变方向描述。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum GradientDir {
    /// 自上而下（默认，用于面板微光泽与顶亮底暗受光）。
    #[default]
    Vertical,
    /// 自左向右（用于能量/加工渐进条）。
    Horizontal,
    /// 任意归一化方向向量（`0.0..=1.0` 矩形局部坐标）。
    Linear {
        /// 起点归一化坐标。
        from: [f32; 2],
        /// 终点归一化坐标。
        to: [f32; 2],
    },
}

/// 柔边阴影几何描述，由下游渲染层转译为柔和透明网格。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    /// 阴影相对本体的偏移 `[dx, dy]`（逻辑像素）。
    pub offset: [f32; 2],
    /// 外扩柔边半径（逻辑像素）。
    pub spread: f32,
    /// 阴影最大不透明度（`0..=255`）。
    pub alpha: u8,
    /// 阴影圆角半径。
    pub radius: Corners,
}

impl Shadow {
    /// 构造标准柔边阴影。
    pub const fn new(offset: [f32; 2], spread: f32, alpha: u8, radius: Corners) -> Self {
        Self {
            offset,
            spread,
            alpha,
            radius,
        }
    }

    /// 浮层与弹窗使用的轻量柔和投影（待实机微调）。
    pub const fn floating(radius: Corners) -> Self {
        Self {
            offset: [0.0, 2.0],
            spread: 4.0,
            alpha: 72,
            radius,
        }
    }
}

/// 文本字体样式族，对应「暮锻曜仪」三字体规范。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FontStyle {
    /// 正文与说明文字。
    #[default]
    Regular,
    /// 标题、按钮与激活标签。
    Semibold,
    /// 等宽数字，强制用于 FPS、坐标、时间、速度/高度、电量/流量与堆叠角标。
    MonoNumeric,
}

/// 语义界面矢量图标种类（与物品图标 `DrawCmd::Item` 独立）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IconKind {
    /// 关闭（×）。
    Close,
    /// 搜索放大镜。
    Search,
    /// 锁定。
    Lock,
    /// 解锁。
    Unlock,
    /// 设置齿轮。
    Gear,
    /// 电力闪电。
    Power,
    /// 物流流向。
    Logistics,
    /// 流体水滴。
    Fluid,
    /// 加工工序。
    Process,
    /// 库网存储。
    Vault,
    /// 告警感叹。
    Warn,
    /// 成功勾选。
    Success,
    /// 信息提示。
    Info,
    /// 向上箭头。
    ArrowUp,
    /// 向下箭头。
    ArrowDown,
    /// 向左箭头。
    ArrowLeft,
    /// 向右箭头。
    ArrowRight,
    /// 收藏星标。
    Star,
    /// 复制。
    Copy,
    /// 增加（+）。
    Plus,
    /// 减少（−）。
    Minus,
    /// 确认勾。
    Check,
    /// 菜单三横线。
    Menu,
    /// 刷新循环箭头。
    Refresh,
}
