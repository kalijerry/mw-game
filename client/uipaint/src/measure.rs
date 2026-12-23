//! 基于 `egui::Fonts` 的真实字体测宽器（实现 [`mw_ui::measure::TextMeasure`]）。
//!
//! 内部附轻量哈希缓存，并通过探针字形检测字体图集重建时自动清空缓存。

use egui::{Color32, FontFamily, FontId, Galley, Painter};
use mw_ui::draw::FontStyle;
use mw_ui::measure::{FallbackMeasure, TextMeasure};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// 注册到 `egui::FontDefinitions` 的中粗字体族名。
pub const SEMIBOLD_FONT_FAMILY: &str = "semibold";

const MAX_CACHE_ENTRIES: usize = 1024;

/// 按 [`FontStyle`] 与逻辑字号解析对应的 `egui::FontId`（无 `semibold` 族时回退 `Proportional`）。
pub fn font_id_for(ctx: &egui::Context, style: FontStyle, size: f32) -> FontId {
    let size = size.max(1.0);
    match style {
        FontStyle::Regular => FontId::proportional(size),
        FontStyle::MonoNumeric => FontId::monospace(size),
        FontStyle::Semibold => {
            let name = FontFamily::Name(Arc::from(SEMIBOLD_FONT_FAMILY));
            if ctx.fonts(|f| f.families().contains(&name)) {
                FontId::new(size, name)
            } else {
                FontId::proportional(size)
            }
        }
    }
}

/// 用 `painter` 实时按最大宽度截断并追加 `…`（供 `DrawCmd::Text { max_width: Some(..) }` 使用）。
pub(crate) fn ellipsize_with_painter(
    painter: &Painter,
    text: &str,
    font: &FontId,
    max_width: f32,
) -> String {
    if max_width <= 0.0 || text.is_empty() {
        return String::new();
    }
    let full = painter
        .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    if full <= max_width {
        return text.to_owned();
    }
    let ell_w = painter
        .layout_no_wrap("…".to_owned(), font.clone(), Color32::WHITE)
        .size()
        .x;
    if ell_w > max_width {
        return String::new();
    }
    let budget = max_width - ell_w;
    let mut out = String::new();
    let mut best = String::new();
    for ch in text.chars() {
        out.push(ch);
        let w = painter
            .layout_no_wrap(out.clone(), font.clone(), Color32::WHITE)
            .size()
            .x;
        if w > budget {
            break;
        }
        best.push(ch);
    }
    best.push('…');
    best
}

#[derive(Default)]
struct CacheState {
    probe: Option<Arc<Galley>>,
    widths: HashMap<(String, FontStyle, u32), f32>,
}

/// 封装 `egui::Context` 真实字体排版的带缓存测宽器。
pub struct EguiTextMeasure {
    ctx: egui::Context,
    cache: RefCell<CacheState>,
}

impl EguiTextMeasure {
    /// 绑定指定 `egui::Context` 创建真实测宽器。
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            ctx,
            cache: RefCell::new(CacheState::default()),
        }
    }

    /// 返回当前已缓存的测宽条目数（便于测试缓存命中与清空行为）。
    pub fn cached_len(&self) -> usize {
        self.cache.borrow().widths.len()
    }

    fn check_atlas(&self, state: &mut CacheState) {
        let probe = self.ctx.fonts_mut(|f| {
            f.layout_no_wrap("·".into(), FontId::proportional(10.0), Color32::WHITE)
        });
        let fresh = state
            .probe
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, &probe));
        if !fresh {
            state.widths.clear();
            state.probe = Some(probe);
        }
    }
}

impl TextMeasure for EguiTextMeasure {
    fn width(&self, text: &str, style: FontStyle, size: f32) -> f32 {
        if size <= 0.0 || text.is_empty() {
            return 0.0;
        }
        if self.ctx.cumulative_pass_nr() == 0 {
            return FallbackMeasure.width(text, style, size);
        }
        let mut state = self.cache.borrow_mut();
        self.check_atlas(&mut state);
        let key = (text.to_owned(), style, (size * 100.0).round() as u32);
        if let Some(&w) = state.widths.get(&key) {
            return w;
        }
        let font = font_id_for(&self.ctx, style, size);
        let w = self
            .ctx
            .fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE))
            .size()
            .x;
        if state.widths.len() >= MAX_CACHE_ENTRIES {
            state.widths.clear();
        }
        state.widths.insert(key, w);
        w
    }

    fn line_height(&self, style: FontStyle, size: f32) -> f32 {
        if size <= 0.0 {
            return 0.0;
        }
        if self.ctx.cumulative_pass_nr() == 0 {
            return FallbackMeasure.line_height(style, size);
        }
        let font = font_id_for(&self.ctx, style, size);
        self.ctx.fonts_mut(|f| f.row_height(&font))
    }
}
