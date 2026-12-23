//! `Ui` 与常驻查询栏的衔接：摆放、换外观和查询接口；分发与叠画见 `ui_lookup.rs`。

use mw_items::{ItemId, PlayerInv};

use crate::draw::{DrawCmd, DrawList, Rect};
use crate::input::{Key, UiEvent};
use crate::lookup_dock::{place, DockView, Placement};
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};

/// 转发给未改动的 `flow_view` 前，将新增窗口图鉴键与修饰键变体映射为旧版等价事件。
pub(crate) fn flow_event(ev: &UiEvent) -> UiEvent {
    match ev.legacy() {
        UiEvent::Key(Key::LookupBack) => UiEvent::Key(Key::Backspace),
        UiEvent::Key(Key::LookupUses | Key::LookupRecipes) => UiEvent::Key(Key::Recipes),
        other => other,
    }
}

impl Ui {
    /// 查询栏此刻的位置；没启用、放不下或当前界面不适合时为 `None`。
    pub fn dock_rect(&self) -> Option<Rect> {
        self.placement().map(|p| p.rect)
    }

    pub(crate) fn raw_placement(&self) -> Option<Placement> {
        let panel = match &self.screen {
            Screen::Inventory(s) => s.panel_rect(),
            Screen::Creative(s) => s.panel_rect(),
            Screen::Machine(s) => s.panel_rect(),
            Screen::Vault(s) => s.panel_rect(),
            Screen::Drive(s) => s.panel_rect(),
            Screen::Cabinet(s) => s.panel_rect(),
            Screen::Pattern(s) => s.panel_rect(),
            Screen::Providers(s) => s.panel_rect(),
            _ => return None,
        };
        self.scope
            .recipe_panel
            .then(|| place(self.size, panel))
            .flatten()
    }

    pub(crate) fn placement(&self) -> Option<Placement> {
        (!self.overlay_hidden)
            .then(|| self.raw_placement())
            .flatten()
    }

    /// 窗口为查询栏让位后画出来的内容（不含查询栏）。
    pub(crate) fn shifted_screen(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
        out: &mut DrawList,
    ) {
        let active_look = match self.screen {
            Screen::Hud => Default::default(),
            _ => self.settings.look(),
        };
        let mut list = DrawList {
            look: active_look,
            ..DrawList::default()
        };
        self.screen_draw(data, player, machine, &mut list);
        out.set_look(active_look);
        match self.placement() {
            Some(p) if p.shift < 0.0 => out.append_shifted(list, p.shift, self.size.0),
            _ => out.append(list),
        }
    }

    /// 搜索框正在接收打字：窗口层此时应把字母键当文字，而不是动作键。
    pub fn dock_typing(&self) -> bool {
        self.dock.focus && self.dock_rect().is_some()
    }

    /// 装入机器等级与流体配方；没有机器内容的宿主不用调。
    pub fn set_station_book(&mut self, book: mw_items::StationBook) {
        self.dock.book = std::rc::Rc::new(book);
    }

    /// 查询栏的状态，便于宿主预选物品。
    pub fn dock_mut(&mut self) -> &mut crate::lookup_dock::LookupDock {
        &mut self.dock
    }

    /// 读取当前收藏栏与配方组仓库。
    pub fn bookmarks(&self) -> &mw_items::BookmarkStore {
        &self.bookmarks
    }

    /// 整体替换收藏栏与配方组仓库（例如启动加载独立收藏文件后注入）。
    pub fn set_bookmarks(&mut self, store: mw_items::BookmarkStore) {
        self.bookmarks = store.clamped();
    }

    /// 更新收藏仓库并在发生变更时返回 [`crate::UiAction::BookmarksChanged`] 供宿主落盘。
    pub fn update_bookmarks(
        &mut self,
        edit: impl FnOnce(&mut mw_items::BookmarkStore) -> bool,
    ) -> Vec<crate::UiAction> {
        if edit(&mut self.bookmarks) {
            self.bookmarks = self.bookmarks.clone().clamped();
            vec![crate::UiAction::BookmarksChanged]
        } else {
            Vec::new()
        }
    }

    /// 指针正指着的物品：按画出来的图标找，任何窗口的格子都适用。
    /// 手上拿着的那一叠画在最后，取第一个命中的即可避开它。
    pub(crate) fn hovered(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<ItemId> {
        let mut list = DrawList::default();
        self.shifted_screen(data, player, machine, &mut list);
        if let Some(p) = self.placement() {
            let marks = &self.settings.bookmarks;
            let view = DockView {
                items: data.items,
                recipes: data.recipes,
                inv: &player.inv,
            };
            self.dock
                .draw(p, view, marks, &self.bookmarks.search_history, &mut list);
        }
        let (x, y) = self.dock.pointer;
        list.cmds.iter().find_map(|c| match c {
            DrawCmd::Item { rect, item, .. } if rect.contains(x, y) => Some(*item),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};

    use crate::draw::DrawList;
    use crate::settings::{Settings, UiBrightness, UiStyle};
    use crate::skin::Look;
    use crate::ui::{Data, Ui};

    #[test]
    fn draw_screen_preserves_skins_and_look_with_or_without_dock() {
        let items = ItemRegistry::default();
        let recipes = RecipeRegistry::default();
        let data = Data {
            items: &items,
            recipes: &recipes,
        };
        let player = PlayerInv::new();
        let mut settings = Settings::default();
        settings.appearance.style = UiStyle::Modern;
        settings.appearance.brightness = UiBrightness::Light;

        // 1. 无常驻查询栏（placement == None）：skins 不得被丢弃，且 out.look 同步为 Light。
        let mut ui = Ui::new((800.0, 600.0), settings.clone());
        ui.open_inventory(false);
        let mut out = DrawList::default();
        ui.draw_screen(&data, &player, None, &mut out);
        assert_eq!(out.look(), Look::Light);
        assert!(
            out.skins.iter().any(|s| s.element == "panel"),
            "无查询栏路径必须完整保留 SkinSpan"
        );

        // 2. 开启查询栏且宽屏 shift == 0.0：同样完整保留 skins 且同步 look。
        let mut wide = Ui::new((1600.0, 900.0), settings.clone());
        wide.scope.enable_recipes();
        wide.open_inventory(false);
        let mut out_wide = DrawList::default();
        wide.draw_screen(&data, &player, None, &mut out_wide);
        assert_eq!(out_wide.look(), Look::Light);
        assert!(
            out_wide.skins.iter().any(|s| s.element == "panel"),
            "含查询栏不偏移路径必须完整保留 SkinSpan"
        );

        // 3. 开启查询栏且窄屏触发 shift < 0.0：完整保留 skins 且同步 look。
        let mut shifted = Ui::new((760.0, 600.0), settings);
        shifted.scope.enable_recipes();
        shifted.open_inventory(false);
        let mut out_shifted = DrawList::default();
        shifted.draw_screen(&data, &player, None, &mut out_shifted);
        assert_eq!(out_shifted.look(), Look::Light);
        assert!(
            out_shifted.skins.iter().any(|s| s.element == "panel"),
            "含查询栏左移路径必须完整保留 SkinSpan"
        );
    }
}
