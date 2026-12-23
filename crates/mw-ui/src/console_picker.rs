//! 工控物流窗口共享的模糊搜索物品选择器辅助状态与绘制（供分拣名单、面件表单、调度节点复用）。
//!
//! 空查询时优先展示背包/已列出的置顶候选，键入任意中英文搜索词（或展开全表）时自动
//! 检索完整 `ItemRegistry` 且仍将背包物品置顶排序。

use mw_items::{ItemId, ItemRegistry};

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::FallbackMeasure;
use crate::skin::Look;
use crate::tokens::{Breakpoint, Radius, FONT_MICRO};
use crate::widgets::controls::search_field;
use crate::widgets::item_picker::fuzzy_match;

/// 搜索框标准高度（逻辑 px）。
pub(crate) const SEARCH_H: f32 = 22.0;
const ALL_BTN_W: f32 = 34.0;

/// 共享的模糊搜索与滚动视窗状态。
#[derive(Clone, Debug, Default)]
pub(crate) struct PickerFilter {
    /// 当前搜索词（支持按显示名或登记键模糊匹配）。
    pub(crate) query: String,
    /// 搜索框是否获得键盘焦点。
    pub(crate) focused: bool,
    /// 是否展开全物品注册表浏览（默认仅展示置顶候选，有搜索词时自动检索全表）。
    pub(crate) show_all: bool,
    /// 当前滚动起始行号。
    pub(crate) scroll_row: usize,
}

impl PickerFilter {
    /// 根据当前查询词与全表开关产出匹配条目 `(ItemId, key)`，始终将置顶项排在最前。
    pub(crate) fn match_items(
        &self,
        pinned: &[ItemId],
        keys: Option<&[String]>,
        reg: Option<&ItemRegistry>,
    ) -> Vec<(ItemId, String)> {
        let q = self.query.trim();
        let search_all = !q.is_empty() || self.show_all;
        let mut out = Vec::new();
        for (i, &id) in pinned.iter().enumerate() {
            let (name, key) = reg
                .filter(|r| (id.0 as usize) < r.len())
                .map(|r| {
                    let d = r.get(id);
                    (d.name.as_str(), d.key.clone())
                })
                .unwrap_or_else(|| {
                    let k = keys.and_then(|ks| ks.get(i)).cloned().unwrap_or_default();
                    ("", k)
                });
            if q.is_empty() || fuzzy_match(name, q) || fuzzy_match(&key, q) {
                out.push((id, key));
            }
        }
        if search_all {
            if let Some(r) = reg {
                for id in r.ids() {
                    if pinned.contains(&id) {
                        continue;
                    }
                    let def = r.get(id);
                    if q.is_empty() || fuzzy_match(&def.name, q) || fuzzy_match(&def.key, q) {
                        out.push((id, def.key.clone()));
                    }
                }
            }
        }
        out
    }

    /// 夹紧滚动行并返回当前视窗可见的条目切片。
    pub(crate) fn visible<'a, T>(&self, items: &'a [T], cols: usize, vis_rows: usize) -> &'a [T] {
        let cols = cols.max(1);
        let vis_rows = vis_rows.max(1);
        let max_row = items.len().div_ceil(cols).saturating_sub(vis_rows);
        let row = self.scroll_row.min(max_row);
        let start = (row * cols).min(items.len());
        let end = (start + vis_rows * cols).min(items.len());
        &items[start..end]
    }

    /// 滚轮翻行。
    pub(crate) fn scroll(&mut self, delta: i32, total: usize, cols: usize, vis_rows: usize) {
        let max_row = total.div_ceil(cols.max(1)).saturating_sub(vis_rows.max(1));
        let next = self.scroll_row as i64 + i64::from(delta.signum());
        self.scroll_row = next.clamp(0, max_row as i64) as usize;
    }

    /// 重置滚动偏移到顶部。
    pub(crate) fn reset_scroll(&mut self) {
        self.scroll_row = 0;
    }

    /// 搜索框区域（右侧为全表切换按钮留出位置）。
    pub(crate) fn field_rect(&self, bar: Rect) -> Rect {
        Rect::new(bar.x, bar.y, (bar.w - ALL_BTN_W - 4.0).max(40.0), bar.h)
    }

    /// 全物品表浏览切换按钮命中区。
    pub(crate) fn all_rect(&self, bar: Rect) -> Rect {
        Rect::new(bar.right() - ALL_BTN_W, bar.y, ALL_BTN_W, bar.h)
    }

    /// 清空按钮命中区（查询非空时有效）。
    pub(crate) fn clear_rect(&self, bar: Rect) -> Option<Rect> {
        let field = self.field_rect(bar);
        (!self.query.is_empty()).then(|| Rect::new(field.right() - 22.0, field.y, 22.0, field.h))
    }

    /// 绘制搜索输入框、匹配计数与右侧全表切换徽章（零发声）。
    pub(crate) fn draw_bar(
        &self,
        out: &mut DrawList,
        bar: Rect,
        pointer: (f32, f32),
        matched: usize,
        total: usize,
    ) {
        let tokens = out.look.tokens();
        let field = self.field_rect(bar);
        let hint = crate::i18n::tr("ui.widget.picker.search");
        let measure = FallbackMeasure;
        let bp = Breakpoint::from_size(bar.w.max(720.0), 720.0);
        search_field(
            out,
            field,
            &self.query,
            &hint,
            self.focused,
            field.contains(pointer.0, pointer.1),
            &measure,
            bp,
        );
        let count_x = if self.query.is_empty() {
            field.right() - 6.0
        } else {
            field.right() - 24.0
        };
        out.styled_text(
            count_x,
            field.y + (field.h - FONT_MICRO) * 0.5,
            format!("{matched}/{total}"),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            None,
            tokens.text_secondary,
            Align::Right,
        );

        let all = self.all_rect(bar);
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let active = self.show_all || !self.query.trim().is_empty();
        let hover = all.contains(pointer.0, pointer.1);
        out.fill_rounded(
            all,
            rad,
            if active {
                tokens.func_logistics.bg
            } else if hover {
                tokens.surface_elevated
            } else {
                tokens.surface_recessed
            },
        );
        out.frame_rounded(
            all,
            rad,
            if active {
                tokens.func_logistics.border
            } else if hover {
                tokens.border_focus
            } else {
                tokens.border_default
            },
            1.0,
        );
        out.styled_text(
            all.x + all.w * 0.5,
            all.y + (all.h - FONT_MICRO) * 0.5,
            crate::i18n::tr("ui.rule.all"),
            FONT_MICRO,
            FontStyle::Semibold,
            Some((all.w - 4.0).max(12.0)),
            if active {
                tokens.func_logistics.fg
            } else {
                tokens.text_secondary
            },
            Align::Center,
        );
    }
}
