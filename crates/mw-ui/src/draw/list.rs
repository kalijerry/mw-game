//! 绘制命令列表 [`DrawList`] 与全部原语写入、裁切栈、皮肤区间和偏移合并辅助方法。

use mw_items::ItemId;

use super::glass;
use super::primitives::{Corners, FontStyle, GradientDir, IconKind, Shadow};
use super::semantics::{semantics_enabled, UiNodeHint};
use super::{Align, Color, DrawCmd, Rect, SkinSpan};
use crate::skin::Look;

/// 渲染器无关的绘制命令缓冲，同时携带材质包皮肤区间与当前生效外观。
#[derive(Clone, Debug, Default)]
pub struct DrawList {
    /// 按绘制顺序排列的命令列表。
    pub cmds: Vec<DrawCmd>,
    /// 与 `cmds` 对齐的界面元素皮肤区间；无覆盖时由后端回退到普通命令。
    pub skins: Vec<SkinSpan>,
    /// 可选语义节点提示（默认 `None`，关闭时不分配）。
    pub(crate) semantics: Option<Vec<UiNodeHint>>,
    /// 当前外观，见 [`crate::skin`]。
    pub(crate) look: Look,
    pub(crate) edit: crate::text_select::EditMark,
}

impl DrawList {
    /// 返回当前绘制列表使用的外观。
    pub fn look(&self) -> Look {
        self.look
    }

    /// 设置当前绘制列表生效的外观。
    pub fn set_look(&mut self, look: Look) {
        self.look = look;
    }

    /// 临时撤下外观换色并返回原外观，画完由调用方写回；「玻璃」的圆角换算仍要保留。
    pub(crate) fn lift_look(&mut self) -> Look {
        match self.look {
            Look::Glass => Look::Glass,
            _ => std::mem::take(&mut self.look),
        }
    }

    /// 清空绘制命令、皮肤区间与已采集语义提示，保留容量复用。
    pub fn clear(&mut self) {
        self.cmds.clear();
        self.skins.clear();
        self.edit.focused_len = 0;
        if let Some(hints) = &mut self.semantics {
            hints.clear();
        }
    }

    /// 开关当前列表的语义提示收集（关闭时释放为 `None`，默认零分配）。
    pub fn set_collect_semantics(&mut self, enabled: bool) {
        if enabled {
            if self.semantics.is_none() {
                self.semantics = Some(Vec::new());
            }
        } else {
            self.semantics = None;
        }
    }

    /// 当前列表是否正在收集语义提示。
    pub fn wants_semantics(&self) -> bool {
        self.semantics.is_some() || semantics_enabled()
    }

    /// 仅在启用语义提示收集时调用 `make` 并记录节点提示（默认零分配）。
    pub fn hint(&mut self, make: impl FnOnce() -> UiNodeHint) {
        if self.semantics.is_none() && semantics_enabled() {
            self.semantics = Some(Vec::new());
        }
        if let Some(hints) = &mut self.semantics {
            hints.push(make());
        }
    }

    /// 读取当前帧已采集的语义节点提示（未启用时为空切片）。
    pub fn hints(&self) -> &[UiNodeHint] {
        self.semantics.as_deref().unwrap_or(&[])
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

    /// 填充直角矩形。
    pub fn fill(&mut self, rect: Rect, color: Color) {
        let color = self.look.fill(color);
        self.cmds.push(glass::fill_cmd(self.look, rect, color));
    }

    /// 绘制直角向内描边。
    pub fn frame(&mut self, rect: Rect, color: Color, width: f32) {
        let color = self.look.frame(color);
        self.cmds
            .push(glass::frame_cmd(self.look, rect, color, width));
    }

    /// 填充圆角矩形（色值直接使用调用方传入的解析结果）。
    pub fn fill_rounded(&mut self, rect: Rect, radius: Corners, color: Color) {
        let radius = glass::soften(self.look, radius);
        self.cmds.push(DrawCmd::FillRounded {
            rect,
            radius,
            color,
        });
    }

    /// 绘制圆角矩形向内描边。
    pub fn frame_rounded(&mut self, rect: Rect, radius: Corners, color: Color, width: f32) {
        let radius = glass::soften(self.look, radius);
        self.cmds.push(DrawCmd::FrameRounded {
            rect,
            radius,
            color,
            width,
        });
    }

    /// 绘制线性渐变填充矩形。
    pub fn gradient(
        &mut self,
        rect: Rect,
        radius: Corners,
        dir: GradientDir,
        start: Color,
        end: Color,
    ) {
        let radius = glass::soften(self.look, radius);
        self.cmds.push(DrawCmd::Gradient {
            rect,
            radius,
            dir,
            start,
            end,
        });
    }

    /// 绘制柔边阴影。
    pub fn shadow(&mut self, rect: Rect, mut shadow: Shadow) {
        shadow.radius = glass::soften(self.look, shadow.radius);
        self.cmds.push(DrawCmd::Shadow { rect, shadow });
    }

    /// 绘制左上 45° 1px 受光高光边。
    pub fn highlight_edge(&mut self, rect: Rect, radius: Corners, color: Color) {
        if let Some(rect) = glass::top_line(self.look, rect, radius) {
            self.cmds.push(DrawCmd::Fill { rect, color });
            return;
        }
        self.cmds.push(DrawCmd::HighlightEdge {
            rect,
            radius,
            color,
        });
    }

    /// 压入裁切矩形（嵌套时与上层裁切取交集）。
    pub fn push_clip(&mut self, rect: Rect) {
        self.cmds.push(DrawCmd::PushClip { rect });
    }

    /// 弹出最近一次压入的裁切矩形。
    pub fn pop_clip(&mut self) {
        self.cmds.push(DrawCmd::PopClip);
    }

    /// 在作用域内应用裁切矩形，自动保证 `PushClip` 与 `PopClip` 成对闭合。
    pub fn with_clip(&mut self, rect: Rect, f: impl FnOnce(&mut Self)) {
        self.push_clip(rect);
        f(self);
        self.pop_clip();
    }

    /// 绘制矢量折线或闭合多边形描边。
    pub fn polyline(&mut self, points: Vec<[f32; 2]>, color: Color, width: f32, closed: bool) {
        self.cmds.push(DrawCmd::Polyline {
            points,
            color,
            width,
            closed,
        });
    }

    /// 绘制矢量圆弧描边（起止角单位为弧度）。
    pub fn arc(
        &mut self,
        center: [f32; 2],
        radius: f32,
        start_angle: f32,
        end_angle: f32,
        color: Color,
        width: f32,
    ) {
        self.cmds.push(DrawCmd::Arc {
            center,
            radius,
            start_angle,
            end_angle,
            color,
            width,
        });
    }

    /// 绘制矢量扇形 / 环形扇区填充（`inner_radius == 0.0` 为实心扇形）。
    pub fn sector(
        &mut self,
        center: [f32; 2],
        inner_radius: f32,
        outer_radius: f32,
        start_angle: f32,
        end_angle: f32,
        color: Color,
    ) {
        self.cmds.push(DrawCmd::Sector {
            center,
            inner_radius,
            outer_radius,
            start_angle,
            end_angle,
            color,
        });
    }

    /// 绘制语义矢量界面图标。
    pub fn icon(&mut self, rect: Rect, kind: IconKind, color: Color) {
        self.cmds.push(DrawCmd::Icon { rect, kind, color });
    }

    /// 绘制常规文本（按当前外观换色，默认 `FontStyle::Regular`、无宽度截断）。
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

    /// 绘制指定字体样式与可选省略宽度的文本（直接使用调用方给定颜色）。
    #[allow(clippy::too_many_arguments)]
    pub fn styled_text(
        &mut self,
        x: f32,
        y: f32,
        text: impl Into<String>,
        size: f32,
        style: FontStyle,
        max_width: Option<f32>,
        color: Color,
        align: Align,
    ) {
        self.cmds.push(DrawCmd::Text {
            x,
            y,
            text: text.into(),
            size,
            style,
            max_width,
            color,
            align,
        });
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
        self.styled_text(x, y, text, size, FontStyle::Regular, None, color, align);
    }

    /// 绘制物品图标。
    pub fn item(&mut self, rect: Rect, item: ItemId, color: Color) {
        self.cmds.push(DrawCmd::Item { rect, item, color });
    }
}
