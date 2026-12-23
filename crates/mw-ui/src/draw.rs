//! 渲染器无关的绘制命令。界面只产出命令列表，后端按自己的方式画出。

use mw_items::ItemId;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(
            self.x + d,
            self.y + d,
            (self.w - 2.0 * d).max(0.0),
            (self.h - 2.0 * d).max(0.0),
        )
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const fn rgb(hex: u32) -> Self {
        Color((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Color(self.0, self.1, self.2, a)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawCmd {
    Fill {
        rect: Rect,
        color: Color,
    },
    /// 向内描边。
    Frame {
        rect: Rect,
        color: Color,
        width: f32,
    },
    /// 文字锚点为 (x, y)：`align` 决定横向对齐，y 为文字顶端。
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        color: Color,
        align: Align,
    },
    /// 物品图标。后端按 `item` 找贴图，没有贴图就用 `color` 画色块。
    Item {
        rect: Rect,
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

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub cmds: Vec<DrawCmd>,
    /// 与 `cmds` 对齐的界面元素皮肤区间；无覆盖时由后端回退到普通命令。
    pub skins: Vec<SkinSpan>,
    /// 当前外观，见 [`crate::skin`]。
    pub(crate) look: crate::skin::Look,
}

impl DrawList {
    /// 返回当前绘制列表使用的外观。
    pub fn look(&self) -> crate::skin::Look {
        self.look
    }

    /// 清空绘制命令与皮肤区间，保留容量复用。
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.skins.clear();
    }

    /// 记录 `element` 的回退绘制命令区间；启用皮肤贴图覆盖时后端可用贴图替代这段命令。
    pub fn skin(&mut self, element: &'static str, rect: Rect, f: impl FnOnce(&mut Self)) {
        let start = self.cmds.len();
        f(self);
        let end = self.cmds.len();
        if end > start {
            self.skins.push(SkinSpan {
                start,
                end,
                element,
                rect,
            });
        }
    }

    pub fn fill(&mut self, rect: Rect, color: Color) {
        let color = self.look.fill(color);
        self.cmds.push(DrawCmd::Fill { rect, color });
    }

    pub fn frame(&mut self, rect: Rect, color: Color, width: f32) {
        let color = self.look.frame(color);
        self.cmds.push(DrawCmd::Frame { rect, color, width });
    }

    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        text: impl Into<String>,
        size: f32,
        color: Color,
        align: Align,
    ) {
        let color = self.look.text(color);
        self.plain_text(x, y, text, size, color, align);
    }

    /// 不随外观换色的文字：格子上的数量、深底提示框。
    pub(crate) fn plain_text(
        &mut self,
        x: f32,
        y: f32,
        text: impl Into<String>,
        size: f32,
        color: Color,
        align: Align,
    ) {
        self.cmds.push(DrawCmd::Text {
            x,
            y,
            text: text.into(),
            size,
            color,
            align,
        });
    }

    pub fn item(&mut self, rect: Rect, item: ItemId, color: Color) {
        self.cmds.push(DrawCmd::Item { rect, item, color });
    }

    /// 把 `other` 横移 `dx` 后接在后面。铺满 `full_width` 的底色不移，避免露边。
    pub(crate) fn append_shifted(&mut self, other: DrawList, dx: f32, full_width: f32) {
        let offset = self.cmds.len();
        self.cmds.extend(other.cmds.into_iter().map(|mut c| {
            match &mut c {
                DrawCmd::Fill { rect, .. } if rect.w >= full_width => {}
                DrawCmd::Fill { rect, .. }
                | DrawCmd::Frame { rect, .. }
                | DrawCmd::Item { rect, .. } => rect.x += dx,
                DrawCmd::Text { x, .. } => *x += dx,
            }
            c
        }));
        self.skins.extend(other.skins.into_iter().map(|mut s| {
            s.start += offset;
            s.end += offset;
            if s.rect.w < full_width {
                s.rect.x += dx;
            }
            s
        }));
    }

    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.cmds.iter().filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }
}

/// 渲染后端实现这一个接口即可接入界面。
pub trait Painter {
    fn paint(&mut self, cmds: &[DrawCmd]);
}
