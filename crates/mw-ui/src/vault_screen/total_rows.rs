//! 从 `vault_screen` 拆出：`total_rows`、`max_first`、`search_rect` 等。

use super::*;

impl VaultScreen {
    pub(super) fn total_rows(&self) -> usize {
        self.rows.len().div_ceil(COLS)
    }

    pub(super) fn max_first(&self) -> usize {
        self.total_rows().saturating_sub(self.lines)
    }

    /// 搜索框。
    pub fn search_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + 100.0,
            self.rect.y + 30.0,
            self.rect.w - 100.0 - PAD,
            22.0,
        )
    }

    /// 左侧栏第 `i` 个按钮：0 栏目、1 排序字段、2 升降序。
    pub fn side_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x - SIDE_W - 6.0,
            self.rect.y + 30.0 + i as f32 * (SIDE + 6.0),
            SIDE_W,
            SIDE,
        )
    }

    /// 可见网格里第 `i` 格（行优先）。
    pub fn cell_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    pub(super) fn track(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - BAR_W,
            self.rect.y + 58.0,
            BAR_W,
            self.lines as f32 * PITCH - 2.0,
        )
    }

    /// 网络物品网格所占的区域；拿着东西点这里就存进去。
    pub fn grid_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 58.0,
            COLS as f32 * PITCH - 2.0,
            self.lines as f32 * PITCH - 2.0,
        )
    }

    pub(super) fn row_at(&self, i: usize) -> Option<&VaultRow> {
        self.rows.get(self.first * COLS + i)
    }

    pub(super) fn changed(&self) -> Vec<UiAction> {
        vec![UiAction::VaultQuery(self.query.clone())]
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        items: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
        }
        if let Some(actions) = self.dispatch_modal_event(ev) {
            return actions;
        }
        if let Some((button, _)) = ev.press_info() {
            if self.update_search_focus(button) {
                return vec![];
            }
        }
        if let Some(actions) = self.bag_event(ev, items, player) {
            return actions;
        }
        self.handle_panel_event(ev, items, player)
    }
}
