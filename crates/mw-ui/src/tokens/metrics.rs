//! 「暮锻曜仪」排版字阶、海拔层级、圆角阶梯、间距与三档响应式断点常量。

use crate::draw::{Corners, FontStyle, Shadow};

/// 7 级字阶逻辑字号（pt）。
pub const FONT_DISPLAY_MIN: f32 = 32.0;
/// Display 主标题默认字号（pt）。
pub const FONT_DISPLAY: f32 = 36.0;
/// Display 主标题上限字号（pt）。
pub const FONT_DISPLAY_MAX: f32 = 40.0;
/// 一级页头字号（pt）。
pub const FONT_H1: f32 = 20.0;
/// 主窗口标题字号（pt）。
pub const FONT_H2: f32 = 15.0;
/// 子卡片与按钮标题字号（pt）。
pub const FONT_TITLE: f32 = 13.5;
/// 常规正文字号（pt）。
pub const FONT_BODY: f32 = 12.5;
/// 单位标注与副说明字号（pt）。
pub const FONT_CAPTION: f32 = 11.0;
/// 物品堆叠角标与紧凑标尺字号（pt）。
pub const FONT_MICRO: f32 = 10.0;

/// 7 级字阶枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeScale {
    /// 主界面徽标、死亡/通关大标（32–40pt）。
    Display,
    /// 全屏菜单页头（20pt）。
    H1,
    /// 主窗口标题栏（15pt）。
    H2,
    /// 卡片标题、按钮正文与提示卡标题（13.5pt）。
    Title,
    /// 常规正文与列表条目（12.5pt）。
    Body,
    /// 副说明、单位、键帽与时间标注（11pt）。
    Caption,
    /// 物品堆叠角标与极紧凑标尺（10pt）。
    Micro,
}

impl TypeScale {
    /// 返回该字阶的标准逻辑字号（pt）。
    pub const fn size(self) -> f32 {
        match self {
            Self::Display => FONT_DISPLAY,
            Self::H1 => FONT_H1,
            Self::H2 => FONT_H2,
            Self::Title => FONT_TITLE,
            Self::Body => FONT_BODY,
            Self::Caption => FONT_CAPTION,
            Self::Micro => FONT_MICRO,
        }
    }

    /// 返回该字阶的推荐行高（逻辑 pt）。
    pub const fn line_height(self) -> f32 {
        let factor = match self {
            Self::Display => 1.15,
            Self::H1 => 1.25,
            Self::H2 => 1.30,
            Self::Title | Self::Caption => 1.35,
            Self::Body => 1.40,
            Self::Micro => 1.25,
        };
        self.size() * factor
    }

    /// 返回该字阶的默认字体样式族。
    pub const fn default_style(self) -> FontStyle {
        match self {
            Self::Display | Self::H1 | Self::H2 | Self::Title => FontStyle::Semibold,
            Self::Body | Self::Caption => FontStyle::Regular,
            Self::Micro => FontStyle::MonoNumeric,
        }
    }
}

/// 五级圆角阶梯（逻辑 px）。
pub const RADIUS_R0: f32 = 0.0;
/// 微圆角：槽位、聊天框与紧凑芯片（2px）。
pub const RADIUS_R1: f32 = 2.0;
/// 控件圆角：按钮、输入框、页签与进度条（4px）。
pub const RADIUS_R2: f32 = 4.0;
/// 窗口圆角：主面板、Tooltip、模态框与 Toast（6px）。
pub const RADIUS_R3: f32 = 6.0;
/// 全圆角胶囊：HUD 胶囊、Toggle 滑轨与状态指示灯（999px）。
pub const RADIUS_R4: f32 = 999.0;

/// 圆角阶梯枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Radius {
    /// `0px`。
    R0,
    /// `2px`。
    R1,
    /// `4px`。
    R2,
    /// `6px`。
    R3,
    /// `999px`（全圆角胶囊）。
    R4,
}

impl Radius {
    /// 返回逻辑半径值。
    pub const fn px(self) -> f32 {
        match self {
            Self::R0 => RADIUS_R0,
            Self::R1 => RADIUS_R1,
            Self::R2 => RADIUS_R2,
            Self::R3 => RADIUS_R3,
            Self::R4 => RADIUS_R4,
        }
    }

    /// 转为四角等半径 [`Corners`]。
    pub const fn corners(self) -> Corners {
        Corners::all(self.px())
    }
}

/// 五级海拔层级（E0–E4）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Elevation {
    /// E0 内凹槽位、输入框、进度/液柱槽底。
    E0 = 0,
    /// E1 主面板 / 工控面板基准层。
    E1 = 1,
    /// E2 浮起控件与卡片层。
    E2 = 2,
    /// E3 浮层、HUD 胶囊、Tooltip 与右键菜单。
    E3 = 3,
    /// E4 模态确认框、暂停/死亡遮罩与语义 Toast。
    E4 = 4,
}

impl Elevation {
    /// 返回该海拔默认建议投影（E0–E2 无外投影，E3–E4 提供轻量柔边阴影）。
    pub const fn shadow(self, radius: Corners) -> Option<Shadow> {
        match self {
            Self::E0 | Self::E1 | Self::E2 => None,
            Self::E3 => Some(Shadow::floating(radius)),
            Self::E4 => Some(Shadow::new([0.0, 4.0], 8.0, 96, radius)),
        }
    }
}

/// 间距与触控热区常量（逻辑 pt）。
pub const SPACE_XS: f32 = 4.0;
/// 紧凑控件间距（8pt）。
pub const SPACE_SM: f32 = 8.0;
/// 标准面板内边距（10pt）。
pub const SPACE_MD: f32 = 10.0;
/// 分组大间距（16pt）。
pub const SPACE_LG: f32 = 16.0;
/// 主菜单留白间距（24pt）。
pub const SPACE_XL: f32 = 24.0;
/// 触控主控件最小命中热区（ADR-0010：44pt）。
pub const TOUCH_TARGET_MIN: f32 = 44.0;
/// 物品槽最小边长（36pt）。
pub const SLOT_MIN: f32 = 36.0;

/// 三档响应式布局断点（桌面 / 手柄 / 安卓横屏）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Breakpoint {
    /// 紧凑横屏或极窄窗：宽 `< 720pt` 或高 `< 420pt`。
    Compact,
    /// 主流桌面与掌机：`720..=1280pt` 且高 `≥ 420pt`。
    Standard,
    /// 宽屏与高分桌面：宽 `> 1280pt` 且高 `≥ 420pt`。
    Wide,
}

impl Breakpoint {
    /// 根据窗口逻辑宽高判定当前响应式断点。
    pub fn from_size(width: f32, height: f32) -> Self {
        if width < 720.0 || height < 420.0 {
            Self::Compact
        } else if width <= 1280.0 {
            Self::Standard
        } else {
            Self::Wide
        }
    }
}
