//! 零图形依赖的文本测宽接口 [`TextMeasure`] 与确定性无头默认实现 [`FallbackMeasure`]。
//!
//! 遵循 ADR-0003 原则 1：`mw-ui` 仅定义测宽契约与可复现的字符估算默认实现，
//! 运行期由 `mw-uipaint` 桥接真实字体度量并注入。

use crate::draw::FontStyle;
use crate::theme::TEXT_SIZE;

/// 文本测宽与省略截断契约（渲染后端无关）。
pub trait TextMeasure {
    /// 估算或测量文本在指定样式族与逻辑字号下的水平宽度（逻辑像素）。
    fn width(&self, text: &str, style: FontStyle, size: f32) -> f32;

    /// 返回指定样式族与字号的推荐行高（逻辑像素）。
    fn line_height(&self, style: FontStyle, size: f32) -> f32 {
        let factor = match style {
            FontStyle::Regular => 1.35,
            FontStyle::Semibold => 1.30,
            FontStyle::MonoNumeric => 1.25,
        };
        size.max(0.0) * factor
    }

    /// 当文本超出 `max_width` 时按字符边界截断并追加省略号 `…`。
    fn ellipsize(&self, text: &str, style: FontStyle, size: f32, max_width: f32) -> String {
        if max_width <= 0.0 || text.is_empty() {
            return String::new();
        }
        if self.width(text, style, size) <= max_width {
            return text.to_owned();
        }
        let ellipsis = "…";
        let ell_w = self.width(ellipsis, style, size);
        if ell_w > max_width {
            return String::new();
        }
        let budget = max_width - ell_w;
        let mut out = String::new();
        let mut used = 0.0;
        let mut buf = [0u8; 4];
        for ch in text.chars() {
            let s = ch.encode_utf8(&mut buf);
            let cw = self.width(s, style, size);
            if used + cw > budget {
                break;
            }
            out.push(ch);
            used += cw;
        }
        out.push('…');
        out
    }
}

/// 确定性无头测宽默认实现，供无窗口/无显卡测试与布局兜底使用。
#[derive(Clone, Copy, Debug, Default)]
pub struct FallbackMeasure;

impl FallbackMeasure {
    fn char_units(ch: char, style: FontStyle) -> f32 {
        match style {
            FontStyle::Regular => {
                if ch.is_ascii() {
                    7.0
                } else {
                    13.0
                }
            }
            FontStyle::Semibold => {
                let base = if ch.is_ascii() { 7.0 } else { 13.0 };
                base * 1.04
            }
            FontStyle::MonoNumeric => {
                if ch.is_ascii_digit() || matches!(ch, '.' | ',' | ':' | '+' | '-' | '/' | '%') {
                    7.5
                } else if ch.is_ascii() {
                    7.0
                } else {
                    13.0
                }
            }
        }
    }
}

impl TextMeasure for FallbackMeasure {
    fn width(&self, text: &str, style: FontStyle, size: f32) -> f32 {
        if size <= 0.0 || text.is_empty() {
            return 0.0;
        }
        let scale = size / TEXT_SIZE;
        text.chars()
            .map(|ch| Self::char_units(ch, style))
            .sum::<f32>()
            * scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_measure_matches_regular_cjk_and_equal_mono_digits() {
        let m = FallbackMeasure;
        assert_eq!(m.width("", FontStyle::Regular, TEXT_SIZE), 0.0);
        assert_eq!(m.width("abc", FontStyle::Regular, TEXT_SIZE), 21.0);
        assert_eq!(m.width("铁锭", FontStyle::Regular, TEXT_SIZE), 26.0);
        assert!(
            m.width("标题", FontStyle::Semibold, TEXT_SIZE)
                > m.width("标题", FontStyle::Regular, TEXT_SIZE)
        );
        // 等宽数字样式下任意同长度数字宽度严格一致。
        let w1 = m.width("111.1", FontStyle::MonoNumeric, 12.5);
        let w8 = m.width("888.8", FontStyle::MonoNumeric, 12.5);
        assert_eq!(w1, w8);
    }

    #[test]
    fn ellipsize_truncates_cleanly_at_utf8_boundaries() {
        let m = FallbackMeasure;
        assert_eq!(
            m.ellipsize("短文", FontStyle::Regular, TEXT_SIZE, 100.0),
            "短文"
        );
        let cut = m.ellipsize("高精度工业压榨机模板", FontStyle::Regular, TEXT_SIZE, 55.0);
        assert!(cut.ends_with('…'));
        assert!(m.width(&cut, FontStyle::Regular, TEXT_SIZE) <= 55.0);
        assert_eq!(
            m.ellipsize("abc", FontStyle::Regular, TEXT_SIZE, 0.0),
            String::new()
        );
    }
}
