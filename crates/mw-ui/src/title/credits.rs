//! 致谢页：基于 [`TextMeasure`] 真实测宽折行、顶部分段切换「致谢名单 / 开源许可」与裁切滚动。

use crate::draw::{FontStyle, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::theme::PAD;
use crate::tokens::FONT_BODY;
use crate::ui_audio::UiSound;

mod draw;
#[cfg(test)]
mod tests;

const SOURCE: &str = include_str!("../../../../CREDITS.md");
const LICENSES: &str = include_str!("../../../../THIRD_PARTY_LICENSES.txt");
const LINE: f32 = 17.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Heading,
    Body,
}

/// 把 `[文字](地址)` 换成文字，去掉行内代码标记。
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        let Some(mid) = rest[open..].find("](").map(|i| open + i) else {
            break;
        };
        let Some(end) = rest[mid..].find(')').map(|i| mid + i) else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..mid]);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.replace('`', "")
}

/// 经 [`TextMeasure`] 真实测宽折行；英文尽量在空格处断开。
fn wrap_measured(text: &str, width: f32, measure: &dyn TextMeasure) -> Vec<String> {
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

/// 文档转成排好版的行。一级标题由面板标题代替。
pub(super) fn layout(source: &str, width: f32) -> Vec<(Kind, String)> {
    let measure = FallbackMeasure;
    let mut out = Vec::new();
    for raw in source.lines().filter(|l| !l.starts_with("# ")) {
        if let Some(h) = raw.strip_prefix("## ") {
            out.push((Kind::Heading, plain(h)));
        } else if raw.is_empty() {
            if out
                .last()
                .is_some_and(|(_, l): &(Kind, String)| !l.is_empty())
            {
                out.push((Kind::Body, String::new()));
            }
        } else {
            let text = match raw.strip_prefix("- ") {
                Some(item) => format!("· {}", plain(item)),
                None => plain(raw),
            };
            out.extend(
                wrap_measured(&text, width, &measure)
                    .into_iter()
                    .map(|l| (Kind::Body, l)),
            );
        }
    }
    out
}

/// 许可证全文原样折行。界面字体缺的几个字符换成可显示的写法，文件本身不改。
fn license_layout(source: &str, width: f32) -> Vec<(Kind, String)> {
    let measure = FallbackMeasure;
    let shown = source
        .replace('©', "(C)")
        .replace('ł', "l")
        .replace('ń', "n");
    shown
        .lines()
        .flat_map(|l| wrap_measured(&l.replace('\t', "    "), width, &measure))
        .map(|l| (Kind::Body, l))
        .collect()
}

/// 可复用的致谢与开源许可页组件（直接读取仓库 `CREDITS.md` 与 `THIRD_PARTY_LICENSES.txt`）。
pub struct CreditsPage {
    size: (f32, f32),
    pointer: (f32, f32),
    lines: Vec<(Kind, String)>,
    scroll: usize,
    licenses: bool,
    focus: Option<usize>,
    sounds: Vec<UiSound>,
}

impl CreditsPage {
    /// 按视口逻辑尺寸创建致谢页。
    pub fn new(size: (f32, f32)) -> Self {
        let mut page = Self {
            size,
            pointer: (0.0, 0.0),
            lines: Vec::new(),
            scroll: 0,
            licenses: false,
            focus: None,
            sounds: Vec::new(),
        };
        page.set_size(size);
        page
    }

    /// 取走积攒的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 更新视口逻辑尺寸并重排正文折行。
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        let width = (self.body_rect().w - 14.0).max(80.0);
        self.lines = if self.licenses {
            license_layout(LICENSES, width)
        } else {
            layout(SOURCE, width)
        };
        self.scroll = self.scroll.min(self.max_scroll());
    }

    /// 重置回致谢名单页签并滚至顶部。
    pub fn reset(&mut self) {
        if self.licenses {
            self.toggle();
        }
        self.scroll = 0;
    }

    fn toggle(&mut self) {
        self.licenses = !self.licenses;
        self.scroll = 0;
        self.set_size(self.size);
    }

    fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 20.0).clamp(240.0, 720.0).min(max_w);
        let h = (self.size.1 - 20.0).max(200.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    /// 顶部分段切换器矩形（致谢名单 / 开源许可证）。
    fn toggle_rect(&self) -> Rect {
        let p = self.panel_rect();
        let w = (p.w - 2.0 * PAD).min(280.0);
        Rect::new(p.right() - PAD - w, p.y + 8.0, w, 26.0)
    }

    fn body_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 42.0,
            (p.w - 2.0 * PAD).max(100.0),
            (p.h - 90.0).max(40.0),
        )
    }

    /// 返回按钮逻辑矩形。
    pub(crate) fn back_rect(&self) -> Rect {
        let p = self.panel_rect();
        Rect::new(p.right() - PAD - 92.0, p.bottom() - PAD - 30.0, 92.0, 30.0)
    }

    fn visible(&self) -> usize {
        (self.body_rect().h / LINE).max(1.0) as usize
    }

    fn max_scroll(&self) -> usize {
        self.lines.len().saturating_sub(self.visible())
    }

    fn scroll_by(&mut self, d: i64) {
        self.scroll = (self.scroll as i64 + d).clamp(0, self.max_scroll() as i64) as usize;
    }

    /// 处理输入事件；返回 `true` 表示关闭致谢页。
    pub fn event(&mut self, ev: &UiEvent) -> bool {
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
            }
            UiEvent::Scroll(d) => self.scroll_by(i64::from(d) * 3),
            UiEvent::Key(Key::Up) => self.scroll_by(-1),
            UiEvent::Key(Key::Down) => self.scroll_by(1),
            UiEvent::Key(Key::PrevPage) => self.scroll_by(-(self.visible() as i64)),
            UiEvent::Key(Key::NextPage) => self.scroll_by(self.visible() as i64),
            UiEvent::Key(Key::Tab) => {
                self.focus = Some(self.focus.map_or(0, |i| 1 - i));
            }
            UiEvent::Key(Key::Left | Key::Right) => {
                self.toggle();
                self.sounds.push(UiSound::Tab);
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return true;
            }
            UiEvent::Key(Key::Enter) => {
                if self.focus == Some(0) {
                    self.toggle();
                    self.sounds.push(UiSound::Tab);
                    return false;
                }
                self.sounds.push(UiSound::Back);
                return true;
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let (x, y) = self.pointer;
                let seg = self.toggle_rect();
                if seg.contains(x, y) {
                    let want_lic = x >= seg.x + seg.w * 0.5;
                    if want_lic != self.licenses || x < seg.x + 4.0 {
                        self.toggle();
                        self.sounds.push(UiSound::Tab);
                    }
                }
                if self.back_rect().contains(x, y) {
                    self.sounds.push(UiSound::Back);
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}
