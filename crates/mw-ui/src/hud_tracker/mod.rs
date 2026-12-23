//! 屏显备料追踪清单 HUD（`HudMaterialTracker`）：在屏幕边角避让区实时显示
//! 已钉选 `ChainMode` 配方组的扁平原料缺口、进度条与色盲友好完成勾号。

mod draw;

pub use draw::draw;

use mw_items::bom::{solve_group, BomOptions, IngredientPool};
use mw_items::flow::FlowBook;
use mw_items::{BookmarkStore, GroupMode, ItemId, PlayerInv};

use crate::draw::Rect;
use crate::hud::hotbar_bounds_rect;
use crate::ui::Data;

/// 同时允许钉选到 HUD 追踪的最大 `ChainMode` 配方组数量。
pub const MAX_PINNED_HUD_GROUPS: usize = 2;
/// 单个追踪组默认最多展示的原料行数（超出折叠为 `+N`）。
pub const DEFAULT_MAX_ROWS: usize = 6;

pub(super) const PANEL_W: f32 = 212.0;
pub(super) const EDGE: f32 = 8.0;
pub(super) const PAD: f32 = 6.0;
pub(super) const HEADER_H: f32 = 20.0;
pub(super) const ROW_H: f32 = 20.0;

/// 屏显备料追踪清单的配置项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudTrackerConfig {
    pub visible: bool,
    pub max_rows: usize,
    pub hide_completed: bool,
    pub collapsed: bool,
}

impl Default for HudTrackerConfig {
    fn default() -> Self {
        Self {
            visible: true,
            max_rows: DEFAULT_MAX_ROWS,
            hide_completed: false,
            collapsed: false,
        }
    }
}

/// 单条原料的实时备料快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedRow {
    pub item_key: String,
    pub item_id: Option<ItemId>,
    pub name: String,
    pub have: u64,
    pub need: u64,
    pub done: bool,
}

/// 单个已钉选 `ChainMode` 配方组的实时追踪快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedGroup {
    pub group_id: String,
    pub title: String,
    pub rows: Vec<TrackedRow>,
    pub total_rows: usize,
    pub done_rows: usize,
    pub hidden_overflow: usize,
    pub all_ready: bool,
}

/// 提取最多 [`MAX_PINNED_HUD_GROUPS`] 个已钉选 `ChainMode` 组并求解实时原料缺口。
pub fn collect_tracked(
    data: &Data,
    player: &PlayerInv,
    bookmarks: &BookmarkStore,
    config: &HudTrackerConfig,
) -> Vec<TrackedGroup> {
    if !config.visible {
        return Vec::new();
    }
    let pinned: Vec<_> = bookmarks
        .groups
        .iter()
        .filter(|g| g.pinned_hud && g.mode == GroupMode::ChainMode && !g.entries.is_empty())
        .take(MAX_PINNED_HUD_GROUPS)
        .collect();
    if pinned.is_empty() {
        return Vec::new();
    }
    let book = FlowBook::new(data.items, data.recipes, &[]);
    let pool = IngredientPool::from_player(data.items, player);
    let cap = config
        .max_rows
        .clamp(1, if pinned.len() > 1 { 4 } else { 12 });
    pinned
        .into_iter()
        .map(|g| {
            let bom = solve_group(
                &book,
                data.items,
                g,
                &bookmarks.preferred,
                &pool,
                BomOptions::default(),
            );
            let total_rows = bom.raw_materials.len();
            let done_rows = bom.raw_materials.iter().filter(|m| m.deficit == 0).count();
            let filtered: Vec<_> = bom
                .raw_materials
                .iter()
                .map(|m| {
                    let item_id = data.items.id(&m.item_key);
                    let name = item_id.map_or_else(
                        || m.item_key.clone(),
                        |id| crate::i18n::item_def_name(data.items.get(id)),
                    );
                    TrackedRow {
                        item_key: m.item_key.clone(),
                        item_id,
                        name,
                        have: m.have,
                        need: m.need,
                        done: m.deficit == 0,
                    }
                })
                .filter(|r| !config.hide_completed || !r.done)
                .collect();
            let shown = filtered.len().min(cap);
            TrackedGroup {
                group_id: g.id.clone(),
                title: g.name.clone(),
                hidden_overflow: filtered.len().saturating_sub(shown),
                rows: filtered.into_iter().take(shown).collect(),
                total_rows,
                done_rows,
                all_ready: total_rows > 0 && done_rows == total_rows,
            }
        })
        .collect()
}

pub(super) fn group_height(g: &TrackedGroup, collapsed: bool) -> f32 {
    if collapsed {
        return HEADER_H + PAD * 2.0;
    }
    let extra = usize::from(g.hidden_overflow > 0) + usize::from(g.all_ready);
    PAD * 2.0 + HEADER_H + (g.rows.len() + extra) as f32 * ROW_H
}

/// 在边角避让区为追踪清单寻找不与快捷栏、准星及外部 `avoid` 矩形重叠的位置。
pub fn place_tracker(
    size: (f32, f32),
    panel_w: f32,
    panel_h: f32,
    survival: bool,
    avoid: &[Rect],
) -> Option<Rect> {
    if size.0 < 220.0 || size.1 < 160.0 || panel_h <= 0.0 {
        return None;
    }
    let w = panel_w.min((size.0 - 2.0 * EDGE).max(120.0));
    let h = panel_h.min((size.1 - 2.0 * EDGE).max(40.0));
    let hotbar = hotbar_bounds_rect(size, survival);
    let cross = Rect::new(size.0 * 0.5 - 24.0, size.1 * 0.5 - 24.0, 48.0, 48.0);
    let clear = |c: Rect| {
        c.x >= EDGE - 0.5
            && c.y >= EDGE - 0.5
            && c.right() <= size.0 - EDGE + 0.5
            && c.bottom() <= size.1 - EDGE + 0.5
            && c.intersect(hotbar).is_none()
            && c.intersect(cross).is_none()
            && avoid.iter().all(|r| c.intersect(*r).is_none())
    };
    let rx = (size.0 - EDGE - w).floor();
    let below_r = avoid
        .iter()
        .filter(|r| r.right() > rx && r.y < size.1 * 0.5)
        .map(Rect::bottom)
        .fold(EDGE, f32::max);
    let below_l = avoid
        .iter()
        .filter(|r| r.x < EDGE + w && r.y < size.1 * 0.5)
        .map(Rect::bottom)
        .fold(EDGE, f32::max);
    let mid_y = ((size.1 - h) * 0.5).floor();
    [
        Rect::new(rx, EDGE, w, h),
        Rect::new(rx, (below_r + 6.0).floor(), w, h),
        Rect::new(EDGE, EDGE, w, h),
        Rect::new(EDGE, (below_l + 6.0).floor(), w, h),
        Rect::new(rx, mid_y, w, h),
        Rect::new(EDGE, mid_y, w, h),
    ]
    .into_iter()
    .find(|&c| clear(c))
}
