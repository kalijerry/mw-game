//! 站点页：右键基因实验室终端这类站点方块，看状态、按按钮。
//!
//! 内容来自 `VoxelGame::site_page_at`，这里只做本地化与摆页。目前只接单机。

use super::VoxelUi;
use mw_play::{SitePage, SiteValue, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::UiAction;
use mw_world::BlockPos;

impl VoxelUi {
    /// 单机右键站点方块：读页面并打开。那里没有站点时什么也不开。
    pub(super) fn open_site(&mut self, game: &VoxelGame, pos: BlockPos) {
        if let Some(page) = game.site_page_at(pos) {
            self.show_site(pos, &page);
            self.ui.notify(UiAction::Opened);
        }
    }

    fn show_site(&mut self, pos: BlockPos, page: &SitePage) {
        let rows = page
            .rows
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    SiteValue::Text(t) => t.clone(),
                    SiteValue::Key(k) => tr(&format!("ui.site.value.{k}")),
                };
                tr_args(&format!("ui.site.row.{key}"), &[("v", &value)])
            })
            .collect();
        let buttons = page
            .actions
            .iter()
            .map(|a| tr(&format!("ui.site.act.{}", a.key)))
            .collect();
        self.site_at = Some((pos, page.actions.clone()));
        let title = tr(&format!("ui.site.title.{}", page.kind));
        self.ui.ui.open_site(title, rows, buttons);
    }

    /// 站点页按钮：发命令并刷新页面，失败时返回给玩家看的提示。
    pub fn press_site(&mut self, game: &mut VoxelGame, index: usize) -> Option<String> {
        let (pos, actions) = self.site_at.clone()?;
        let failed = game
            .site_press(pos, actions.get(index)?)
            .err()
            .map(|e| tr_args("desk.vui.site_failed", &[("err", &e)]));
        if let Some(page) = game.site_page_at(pos) {
            self.show_site(pos, &page);
        }
        failed
    }
}
