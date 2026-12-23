//! `Ui` 与左收藏栏、右查询栏的衔接：三栏布局、收藏接口、悬停定位与热键分发；事件主循环见 `ui_lookup.rs`。

use mw_items::{Inventory, ItemId, PlayerInv};

use crate::action::UiAction;
use crate::bookmark_rail::RailLookup;
use crate::draw::{DrawCmd, DrawList, Rect};
use crate::input::{Key, UiEvent};
use crate::layout_3col::{compute as compute_3col, Layout3Col};
use crate::lookup_dock::{placement_from, DockMode, Placement};
use crate::machine::MachineModel;
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;

/// 转发给未改动的 `flow_view` 前，将新增窗口图鉴键与修饰键变体映射为旧版等价事件。
pub(crate) fn flow_event(ev: &UiEvent) -> UiEvent {
    match ev.legacy() {
        UiEvent::Key(Key::LookupBack) => UiEvent::Key(Key::Backspace),
        UiEvent::Key(Key::LookupUses | Key::LookupRecipes) => UiEvent::Key(Key::Recipes),
        other => other,
    }
}

impl Ui {
    /// 三栏协同布局结果（左收藏栏 + 中主屏 + 右查询栏 + 配方弹窗区）。
    pub fn layout_3col(&self) -> Option<Layout3Col> {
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
            .then(|| compute_3col(self.size, panel, self.rail.drawer_open()))
            .flatten()
    }

    /// 右侧查询栏此刻的位置；没启用、放不下或当前界面不适合时为 `None`。
    pub fn dock_rect(&self) -> Option<Rect> {
        self.placement().map(|p| p.rect)
    }

    /// 左侧收藏栏此刻的主区域（并排态为左栏，窄屏折叠态为左上角展开按钮，抽屉态为抽屉主体）。
    pub fn rail_rect(&self) -> Option<Rect> {
        self.layout_3col().map(|l| l.rail.primary_rect())
    }

    pub(crate) fn placement(&self) -> Option<Placement> {
        let lay = self.layout_3col()?;
        lay.right_dock.map(|r| placement_from(r, lay.center_shift))
    }

    /// 窗口为左右边栏让位后画出来的内容（不含左右边栏）。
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
        match self.layout_3col() {
            Some(l) if l.center_shift.abs() > 0.01 => {
                out.append_shifted(list, l.center_shift, self.size.0)
            }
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

    /// 左侧收藏栏状态机引用，供宿主或测试查询折叠/撤销状态。
    pub fn rail_mut(&mut self) -> &mut crate::bookmark_rail::BookmarkRail {
        &mut self.rail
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
    ) -> Vec<UiAction> {
        if edit(&mut self.bookmarks) {
            self.bookmarks = self.bookmarks.clone().clamped();
            vec![UiAction::BookmarksChanged]
        } else {
            Vec::new()
        }
    }

    /// 指针正指着的物品：按画出来的图标找，任何窗口的格子都适用。
    pub(crate) fn hovered(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<ItemId> {
        if let Some(lay) = self.layout_3col() {
            if let Some((gid, idx)) = self.rail.hovered_entry(lay.rail, &self.bookmarks) {
                if let Some(key) = self
                    .bookmarks
                    .group(&gid)
                    .and_then(|g| g.entries.get(idx))
                    .map(|e| e.item_key())
                {
                    if let Some(id) = data.items.id(key) {
                        return Some(id);
                    }
                }
            }
        }
        let mut list = DrawList::default();
        self.shifted_screen(data, player, machine, &mut list);
        if let Some(p) = self.placement() {
            self.dock
                .draw(p, data.items, &self.settings.bookmarks, &mut list);
        }
        let (x, y) = self.dock.pointer;
        list.cmds.iter().find_map(|c| match c {
            DrawCmd::Item { rect, item, .. } if rect.contains(x, y) => Some(*item),
            _ => None,
        })
    }

    /// 执行左栏点击条目产出的配方/用途查询请求。
    pub(crate) fn apply_rail_lookup(&mut self, lookup: RailLookup, data: &Data, inv: &Inventory) {
        match lookup {
            RailLookup::Item { key, uses } => {
                if let Some(id) = data.items.id(&key) {
                    let mode = if uses {
                        DockMode::UsedFor
                    } else {
                        DockMode::HowToMake
                    };
                    self.dock.show(id, mode);
                }
            }
            RailLookup::SavedRecipe {
                recipe_id,
                output_key,
            } => {
                if let Some(id) = data.items.id(&output_key) {
                    self.dock
                        .window
                        .open_recipe(id, &recipe_id, data, inv, &self.dock.book);
                }
            }
        }
    }

    /// 处理悬停收藏快捷键：`A`、`Shift+A`、`Ctrl+Shift+A`。
    pub(crate) fn handle_bookmark_key(
        &mut self,
        lay: Layout3Col,
        ev: &UiEvent,
        data: &Data,
        player: &PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Option<Vec<UiAction>> {
        if self.dock.focus {
            return None;
        }
        let (key, mods) = ev.key_info()?;
        let action = match key {
            Key::BookmarkSaveChain => 2,
            Key::BookmarkSaveRecipe => 1,
            Key::BookmarkToggle if mods.ctrl && mods.shift => 2,
            Key::BookmarkToggle if mods.shift => 1,
            Key::BookmarkToggle => 0,
            _ => return None,
        };
        if action == 0 {
            if let Some((gid, idx)) = self.rail.hovered_entry(lay.rail, &self.bookmarks) {
                if let Some(g) = self.bookmarks.group_mut(&gid) {
                    if idx < g.entries.len() {
                        g.entries.remove(idx);
                        self.rail.push_sound(UiSound::Toggle(false));
                        return Some(vec![UiAction::BookmarksChanged]);
                    }
                }
            }
            let item = self.hovered(data, player, machine)?;
            let key = data.items.get(item).key.clone();
            let gid = self
                .rail
                .active_group_id(&self.bookmarks)
                .map(str::to_owned);
            let added = self.bookmarks.toggle_item(gid.as_deref(), &key);
            self.rail.push_sound(UiSound::Toggle(added));
            return Some(vec![UiAction::BookmarksChanged]);
        }
        if action == 1 {
            if let Some(gid) = self.rail.hovered_group_header(lay.rail, &self.bookmarks) {
                if self.rail.delete_group(&mut self.bookmarks, &gid) {
                    return Some(vec![UiAction::BookmarksChanged]);
                }
            }
        }
        let item = self.hovered(data, player, machine)?;
        let changed =
            self.rail
                .save_item_recipe(&mut self.bookmarks, item, action == 2, data, &player.inv);
        Some(if changed {
            vec![UiAction::BookmarksChanged]
        } else {
            vec![]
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

        for (size, recipes_on) in [
            ((800.0, 600.0), false),
            ((1600.0, 900.0), true),
            ((760.0, 600.0), true),
        ] {
            let mut ui = Ui::new(size, settings.clone());
            if recipes_on {
                ui.scope.enable_recipes();
            }
            ui.open_inventory(false);
            let mut out = DrawList::default();
            ui.draw_screen(&data, &player, None, &mut out);
            assert_eq!(out.look(), Look::Light);
            assert!(out.skins.iter().any(|s| s.element == "panel"));
        }
    }
}
