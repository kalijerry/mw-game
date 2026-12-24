//! 从 `pad_nav` 拆出：`move_rect_focus`、`step`、`label` 等。

use super::*;

/// 在任意矩形集合（含不规则多区域背包布局）中按方向选择最近邻焦点下标。
///
/// 若当前没有焦点则选择 `fallback`（越界时回落到 `0`）；若严格方向内无目标则保持当前下标。
pub fn move_rect_focus(
    rects: &[Rect],
    current: Option<usize>,
    dir: NavDir,
    fallback: usize,
) -> Option<usize> {
    if rects.is_empty() {
        return None;
    }
    let Some(cur) = current.filter(|&i| i < rects.len()) else {
        return Some(fallback.min(rects.len() - 1));
    };
    let origin = rects[cur];
    let (ox, oy) = (origin.x + origin.w * 0.5, origin.y + origin.h * 0.5);
    let mut best: Option<(usize, f32)> = None;
    for (i, r) in rects.iter().enumerate() {
        if i == cur {
            continue;
        }
        let (dx, dy) = (r.x + r.w * 0.5 - ox, r.y + r.h * 0.5 - oy);
        let (primary, cross) = match dir {
            NavDir::Up if dy < -2.0 => (-dy, dx.abs()),
            NavDir::Down if dy > 2.0 => (dy, dx.abs()),
            NavDir::Left if dx < -2.0 => (-dx, dy.abs()),
            NavDir::Right if dx > 2.0 => (dx, dy.abs()),
            _ => continue,
        };
        let score = primary + cross * 2.5;
        if best.is_none_or(|(_, s)| score < s) {
            best = Some((i, score));
        }
    }
    Some(best.map_or(cur, |(i, _)| i))
}

impl FocusColumn {
    /// 按 `LB` (`dir < 0`) / `RB` (`dir > 0`) 在可用栏位间循环跃迁。
    pub fn step(self, dir: i32, has_rail: bool, has_dock: bool) -> Self {
        let mut order = Vec::with_capacity(3);
        if has_rail {
            order.push(Self::LeftRail);
        }
        order.push(Self::Center);
        if has_dock {
            order.push(Self::RightDock);
        }
        let pos = order.iter().position(|&c| c == self).unwrap_or(0) as i32;
        order[(pos + dir.signum()).rem_euclid(order.len() as i32) as usize]
    }
}

impl PadQuickAction {
    pub fn label(self) -> String {
        let key = match self {
            Self::BookmarkItem => "ui.pad.atlas.bookmark",
            Self::SaveRecipe => "ui.pad.atlas.save_recipe",
            Self::SaveChain => "ui.pad.atlas.save_chain",
            Self::LookupRecipes => "ui.pad.atlas.lookup_recipes",
            Self::LookupUses => "ui.pad.atlas.lookup_uses",
            Self::OpenBom => "ui.pad.atlas.open_bom",
            Self::FillOne => "ui.pad.atlas.fill_one",
            Self::FillMax => "ui.pad.atlas.fill_max",
            Self::ChainCraft => "ui.pad.atlas.chain_craft",
            Self::PinHud => "ui.pad.atlas.pin_hud",
            Self::ExportPreset => "ui.pad.atlas.export_preset",
            Self::ImportPreset => "ui.pad.atlas.import_preset",
        };
        crate::i18n::tr(key)
    }
}

impl PadActionMenu {
    pub fn rect(&self, screen: (f32, f32), touch: bool) -> (Rect, f32) {
        let rh = if touch { 44.0 } else { 36.0 };
        let w = 188.0_f32.min((screen.0 - 16.0).max(140.0));
        let h = 30.0 + self.items.len() as f32 * rh;
        let x = self
            .anchor
            .0
            .clamp(8.0, (screen.0 - w - 8.0).max(8.0))
            .floor();
        let y = self
            .anchor
            .1
            .clamp(8.0, (screen.1 - h - 8.0).max(8.0))
            .floor();
        (Rect::new(x, y, w, h), rh)
    }

    pub fn row_rects(&self, screen: (f32, f32), touch: bool) -> Vec<Rect> {
        let (r, rh) = self.rect(screen, touch);
        (0..self.items.len())
            .map(|i| Rect::new(r.x + 4.0, r.y + 24.0 + i as f32 * rh, r.w - 8.0, rh - 2.0))
            .collect()
    }
}
