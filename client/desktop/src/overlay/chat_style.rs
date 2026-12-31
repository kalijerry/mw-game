//! 聊天框、候选浮层与参数提示框的集中样式与复用绘制助手。

use egui::{Color32, Painter, Rect, Stroke, StrokeKind};
use mw_chat::Kind;
use mw_ui::draw::Color;
use mw_ui::theme;

/// 面板与浮层的微圆角半径（逻辑像素）。
pub(super) const PANEL_RADIUS: f32 = 2.0;
/// 选中高亮条的微圆角半径（逻辑像素）。
pub(super) const HIGHLIGHT_RADIUS: f32 = 2.0;
/// 常规与聚焦边框线宽（逻辑像素）。
pub(super) const BORDER_WIDTH: f32 = 1.0;
/// 输入光标线宽（逻辑像素）。
pub(super) const CARET_WIDTH: f32 = 1.5;

/// 输入框左侧模式提示符预留槽宽（含右侧小间距，逻辑像素）。
pub(super) const PROMPT_SLOT_W: f32 = 16.0;
/// 输入框右侧字数计数器与正文之间的间距（逻辑像素）。
pub(super) const COUNTER_GAP: f32 = 6.0;
/// 输入框水平内边距（逻辑像素）。
pub(super) const INPUT_PAD_X: f32 = 8.0;
/// 输入框垂直内边距（逻辑像素）。
pub(super) const INPUT_PAD_Y: f32 = 4.0;
/// 输入框最小高度（逻辑像素）。
pub(super) const INPUT_MIN_HEIGHT: f32 = 26.0;

/// 候选与参数浮层的水平内边距（逻辑像素）。
pub(super) const POPUP_PAD_X: f32 = 8.0;
/// 候选与参数浮层的垂直内边距（逻辑像素）。
pub(super) const POPUP_PAD_Y: f32 = 5.0;
/// 浮层之间的垂直间距（逻辑像素）。
pub(super) const POPUP_GAP: f32 = 4.0;
/// 名字候选竖列表每行高度（逻辑像素）。
pub(super) const NAME_ROW_HEIGHT: f32 = 20.0;
/// 名字候选竖列表最大可见行数。
pub(super) const NAME_MAX_ROWS: usize = 8;
/// 名字候选竖列表最大宽度（逻辑像素）。
pub(super) const NAME_MAX_WIDTH: f32 = 460.0;
/// 横排候选标签一次最多展示条数。
pub(super) const HINT_MAX_COUNT: usize = 8;
/// 横排候选标签内部留白与间距（逻辑像素）。
pub(super) const CHIP_PAD_X: f32 = 6.0;
pub(super) const CHIP_PAD_Y: f32 = 2.0;
pub(super) const HINT_CHIP_GAP_X: f32 = 4.0;
pub(super) const HINT_CHIP_GAP_Y: f32 = 3.0;
/// 打开态消息区轻量背板外扩像素。
pub(super) const BACKDROP_PAD: f32 = 4.0;

/// 聊天各区块字号（逻辑像素）。
pub(super) const MSG_FONT_SIZE: f32 = 15.0;
pub(super) const PLACEHOLDER_FONT_SIZE: f32 = 13.5;
pub(super) const PROMPT_FONT_SIZE: f32 = 15.0;
pub(super) const COUNTER_FONT_SIZE: f32 = 11.5;
pub(super) const HINT_FONT_SIZE: f32 = 13.0;
pub(super) const NAME_FONT_SIZE: f32 = 13.5;
pub(super) const USAGE_FONT_SIZE: f32 = 13.5;
pub(super) const DESC_FONT_SIZE: f32 = 12.5;

/// 输入最大字符数（镜像自 `mw_chat::input::MAX_LEN`，该常量为私有）。
pub(super) const INPUT_MAX_LEN: usize = 256;
/// 字数计数器开始显示的阈值（字符数）。
pub(super) const COUNTER_SHOW_AT: usize = 200;

/// 将 `mw_ui::draw::Color` 按指定不透明度转换为 `egui::Color32`。
pub(super) const fn theme_c32(color: Color, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(color.0, color.1, color.2, alpha)
}

/// 将 `mw_ui::draw::Color` 转换为不透明 `egui::Color32`。
pub(super) const fn theme_rgb(color: Color) -> Color32 {
    Color32::from_rgb(color.0, color.1, color.2)
}

/// 面板统一深青灰高不透明底色（复用 `TIP_BG`）。
pub(super) const fn panel_bg() -> Color32 {
    theme_c32(theme::TIP_BG, theme::TIP_BG.3)
}

/// 面板常规暗描边。
pub(super) const fn panel_edge() -> Color32 {
    theme_c32(theme::PANEL_EDGE, 240)
}

/// 输入框聚焦时的暖铜细描边。
pub(super) const fn panel_edge_focus() -> Color32 {
    theme_c32(theme::ACCENT, 220)
}

/// 面板上沿 1px 微高光。
pub(super) const fn panel_light() -> Color32 {
    theme_c32(theme::PANEL_LIGHT, 110)
}

/// 未选中横排候选标签底色。
pub(super) const fn slot_bg() -> Color32 {
    theme_c32(theme::SLOT, 175)
}

/// 候选选中项暖铜暗高亮底色。
pub(super) const fn highlight_bg() -> Color32 {
    theme_c32(theme::ACCENT_DIM, 215)
}

/// 候选选中项暖铜细描边。
pub(super) const fn highlight_edge() -> Color32 {
    theme_c32(theme::ACCENT, 150)
}

/// 暖铜强调色（光标、命令提示符、当前参数高亮）。
pub(super) const fn accent() -> Color32 {
    theme_rgb(theme::ACCENT)
}

/// 警告与超限色（满字数、参数过多、错误消息）。
pub(super) const fn warn() -> Color32 {
    theme_rgb(theme::WARN)
}

/// 正文主文字色。
pub(super) const fn text_main() -> Color32 {
    theme_rgb(theme::TEXT)
}

/// 辅助、占位、说明与未高亮用法文字色。
pub(super) const fn text_dim() -> Color32 {
    theme_rgb(theme::TEXT_DIM)
}

/// 聊天框打开时消息区的轻量半透明背板。
pub(super) const fn open_backdrop() -> Color32 {
    theme_c32(theme::SCRIM, 96)
}

/// 根据消息类型返回与深青灰暖铜主题协调的分类色。
pub(super) const fn kind_color(kind: Kind) -> Color32 {
    match kind {
        Kind::Player => text_main(),
        Kind::System => Color32::from_rgb(168, 210, 228),
        Kind::Error => warn(),
        Kind::Action => Color32::from_rgb(198, 176, 220),
    }
}

/// 浅色底板上的分类色：亮蓝、浅紫和浅字在浅底上看不清，换成深色。
pub(super) fn kind_color_on_light(kind: Kind, text: Color32, error: Color32) -> Color32 {
    match kind {
        Kind::Player => text,
        Kind::System => Color32::from_rgb(30, 86, 120),
        Kind::Error => error,
        Kind::Action => Color32::from_rgb(92, 62, 128),
    }
}

/// 判断输入内容是否处于 `/` 斜杠命令模式。
pub(super) fn is_command_mode(text: &str) -> bool {
    text.starts_with('/')
}

/// 返回输入框左侧提示符字符与颜色；命令模式切为暖铜强调色，避免与正文 `/` 重复。
pub(super) fn prompt_glyph(text: &str) -> (&'static str, Color32) {
    if is_command_mode(text) {
        (">", accent())
    } else {
        (">", text_dim())
    }
}

/// 按当前字符数决定是否显示字数计数及其文字色。
///
/// 低于 `COUNTER_SHOW_AT`（200）时隐藏；`200..256` 使用 `TEXT_DIM`；达到或超过
/// `INPUT_MAX_LEN`（256）时切为 `WARN`。
pub(super) fn counter_state(char_count: usize) -> Option<(String, Color32)> {
    if char_count < COUNTER_SHOW_AT {
        return None;
    }
    let color = if char_count >= INPUT_MAX_LEN {
        warn()
    } else {
        text_dim()
    };
    Some((format!("{char_count}/{INPUT_MAX_LEN}"), color))
}

/// 绘制聊天统一风格的深青灰面板（微圆角底色、上沿细高光与内描边）。
pub(super) fn paint_panel(p: &Painter, rect: Rect, border_color: Color32) {
    p.rect_filled(rect, PANEL_RADIUS, panel_bg());
    let inset = PANEL_RADIUS.max(1.0);
    if rect.width() > inset * 2.0 && rect.height() > 3.0 {
        let y = rect.top() + BORDER_WIDTH + 0.5;
        p.line_segment(
            [
                egui::pos2(rect.left() + inset, y),
                egui::pos2(rect.right() - inset, y),
            ],
            Stroke::new(1.0, panel_light()),
        );
    }
    p.rect_stroke(
        rect,
        PANEL_RADIUS,
        Stroke::new(BORDER_WIDTH, border_color),
        StrokeKind::Inside,
    );
}
