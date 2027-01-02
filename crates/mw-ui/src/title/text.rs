//! 标题菜单多个页面共用的正文折行。

use crate::draw::FontStyle;
use crate::measure::TextMeasure;
use crate::tokens::FONT_BODY;

/// 经 [`TextMeasure`] 真实测宽折行；英文尽量在空格处断开。
pub(crate) fn wrap_measured(text: &str, width: f32, measure: &dyn TextMeasure) -> Vec<String> {
    let mut lines = Vec::new();
    let (mut line, mut used) = (String::new(), 0.0);
    let mut buf = [0u8; 4];
    for c in text.chars() {
        let cw = measure.width(c.encode_utf8(&mut buf), FontStyle::Regular, FONT_BODY);
        if used + cw > width && !line.is_empty() {
            let cut = match line.rfind(' ') {
                Some(i) if c.is_ascii() && c != ' ' && i > 0 => i + 1,
                _ => line.len(),
            };
            let tail = line.split_off(cut);
            used = measure.width(&tail, FontStyle::Regular, FONT_BODY);
            lines.push(std::mem::replace(&mut line, tail));
        }
        line.push(c);
        used += cw;
    }
    lines.push(line);
    lines
}
