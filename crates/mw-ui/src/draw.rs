//! 渲染器无关的绘制命令。界面只产出命令列表，后端按自己的方式画出。

mod glass;
mod list;
mod merge;
mod primitives;
mod semantics;
mod semantics_hints;
#[cfg(test)]
mod tests;

pub use list::DrawList;
pub use primitives::{Corners, FontStyle, GradientDir, IconKind, Shadow};
pub use semantics::{semantics_enabled, set_semantics_enabled, UiNodeHint, UiRole};
pub(crate) use semantics_hints::{
    hint_button, hint_dialog, hint_label, hint_label_id, hint_progress, hint_slider, hint_slot,
    hint_tab, hint_text_input, hint_toggle, hint_toggle_labeled, hint_tooltip, label_last_hint,
    set_hint_ids_from, set_last_hint_id,
};

use mw_items::ItemId;
use serde::{Deserialize, Serialize};

/// 逻辑像素矩形。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// 左边缘 X 坐标。
    pub x: f32,
    /// 上边缘 Y 坐标。
    pub y: f32,
    /// 矩形宽度。
    pub w: f32,
    /// 矩形高度。
    pub h: f32,
}

impl Rect {
    /// 按左上角与宽高构造矩形。
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// 判断点 `(px, py)` 是否落在矩形内（左闭右开、上闭下开）。
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    /// 向内收缩 `d` 逻辑像素，宽高不小于零。
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(
            self.x + d,
            self.y + d,
            (self.w - 2.0 * d).max(0.0),
            (self.h - 2.0 * d).max(0.0),
        )
    }

    /// 计算与另一矩形的交集（用于嵌套裁切计算）；无交集返回 `None`。
    pub fn intersect(&self, other: Rect) -> Option<Rect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        (x1 > x0 && y1 > y0).then_some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    }

    /// 右边缘 X 坐标。
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// 下边缘 Y 坐标。
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// 8 位 sRGBA 颜色（非预乘）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    /// 从 24 位 `0xRRGGBB` 构造不透明颜色。
    pub const fn rgb(hex: u32) -> Self {
        Color((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
    }

    /// 构造带指定透明度的 RGBA 颜色。
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color(r, g, b, a)
    }

    /// 返回替换为新透明度 `a` 后的颜色。
    pub const fn with_alpha(self, a: u8) -> Self {
        Color(self.0, self.1, self.2, a)
    }
}

/// 文本水平对齐方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Align {
    /// 左对齐。
    Left,
    /// 水平居中。
    Center,
    /// 右对齐。
    Right,
}

mod item_id_serde {
    use mw_items::ItemId;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(item: &ItemId, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(item.0)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<ItemId, D::Error> {
        u32::deserialize(d).map(ItemId)
    }
}

/// 渲染后端无关的绘制指令。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum DrawCmd {
    /// 直角实色填充。
    Fill { rect: Rect, color: Color },
    /// 直角向内描边。
    Frame {
        rect: Rect,
        color: Color,
        width: f32,
    },
    /// 圆角实色填充。
    FillRounded {
        rect: Rect,
        radius: Corners,
        color: Color,
    },
    /// 圆角向内描边。
    FrameRounded {
        rect: Rect,
        radius: Corners,
        color: Color,
        width: f32,
    },
    /// 线性渐变填充（由渲染层经 4 顶点网格插值绘制）。
    Gradient {
        rect: Rect,
        radius: Corners,
        dir: GradientDir,
        start: Color,
        end: Color,
    },
    /// 柔边阴影描述。
    Shadow { rect: Rect, shadow: Shadow },
    /// 左上 45° 1px 受光高光边。
    HighlightEdge {
        rect: Rect,
        radius: Corners,
        color: Color,
    },
    /// 压入裁切区域（与上层裁切取交集）。
    PushClip { rect: Rect },
    /// 弹出最近一次压入的裁切区域。
    PopClip,
    /// 矢量折线或闭合多边形描边。
    Polyline {
        points: Vec<[f32; 2]>,
        color: Color,
        width: f32,
        closed: bool,
    },
    /// 矢量圆弧描边（起止角单位弧度）。
    Arc {
        center: [f32; 2],
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        color: Color,
        width: f32,
    },
    /// 矢量扇形 / 环形扇区填充。
    Sector {
        center: [f32; 2],
        inner_radius: f32,
        outer_radius: f32,
        start_angle: f32,
        end_angle: f32,
        color: Color,
    },
    /// 语义矢量界面图标。
    Icon {
        rect: Rect,
        kind: IconKind,
        color: Color,
    },
    /// 文字锚点为 `(x, y)`：`align` 决定横向对齐，`y` 为文字顶端。
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        #[serde(default)]
        style: FontStyle,
        #[serde(default)]
        max_width: Option<f32>,
        color: Color,
        align: Align,
    },
    /// 物品图标。后端按 `item` 找贴图，没有贴图就用 `color` 画色块。
    Item {
        rect: Rect,
        #[serde(with = "item_id_serde")]
        item: ItemId,
        color: Color,
    },
}

/// 记录一段由材质包界面元素覆盖的绘制命令区间（`[start, end)`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinSpan {
    /// 对应 `cmds` 中的起始下标。
    pub start: usize,
    /// 对应 `cmds` 中的结束下标（不含）。
    pub end: usize,
    /// 对应 `gui.json` 中 `elements` 的键名（如 `"panel"`、`"slot"`）。
    pub element: &'static str,
    /// 目标矩形（逻辑像素）。
    pub rect: Rect,
}

/// 渲染后端实现这一个接口即可接入界面。
pub trait Painter {
    /// 绘制一批渲染后端无关的命令。
    fn paint(&mut self, cmds: &[DrawCmd]);
}
