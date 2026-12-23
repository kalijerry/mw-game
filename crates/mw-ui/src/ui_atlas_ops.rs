//! 三栏图鉴动作执行、连锁合成、批量填料与 HUD 追踪宿主接口。

use mw_items::bom::{solve_group, BomOptions, IngredientPool};
use mw_items::flow::{FlowBook, Res};
use mw_items::lookup::how_to_make;
use mw_items::{GroupMode, PlayerInv};

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::hud;
use crate::hud_tracker::HudTrackerConfig;
use crate::inventory_screen::fill::FillState;
use crate::lookup_dock::DockMode;
use crate::machine::MachineModel;
use crate::pad_nav::{FocusColumn, PadActionMenu, PadQuickAction};
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;

impl Ui {
    /// 手柄改键页是否正在等待手柄按键。
    pub fn listening_pad(&self) -> bool {
        matches!(&self.screen, Screen::Menu(m) if m.listening_pad())
    }

    /// 把手柄按键绑给手柄改键页里正在等待的动作，并同步设置。
    pub fn bind_pad(&mut self, button: crate::keybinds::gamepad::PadButton) -> Vec<UiAction> {
        let Screen::Menu(m) = &mut self.screen else {
            return vec![];
        };
        let actions = m.bind_pad(button);
        self.settings = m.settings.clone();
        actions
    }

    /// 读取 HUD 备料追踪配置。
    pub fn hud_tracker_config(&self) -> &HudTrackerConfig {
        &self.hud_tracker
    }

    /// 修改 HUD 备料追踪配置（显隐、最大行数、隐藏已齐、折叠）。
    pub fn hud_tracker_config_mut(&mut self) -> &mut HudTrackerConfig {
        &mut self.hud_tracker
    }

    /// 注入外部 HUD 避让矩形（如小地图、任务卡片、状态栏、聊天框）。
    pub fn set_hud_avoid(&mut self, rects: Vec<Rect>) {
        self.hud_avoid = rects;
    }

    /// 绘制常驻 HUD（快捷栏/准星）并叠加已钉选的屏角备料追踪清单，返回追踪清单外框。
    pub fn draw_hud(
        &self,
        data: &Data,
        player: &PlayerInv,
        size: (f32, f32),
        survival: bool,
        out: &mut DrawList,
    ) -> Option<Rect> {
        let scoped = self.scope.cached_recipes(data.recipes, &self.dock.cache);
        let sd = Data {
            items: data.items,
            recipes: &scoped,
        };
        out.set_look(self.settings.look());
        hud::draw_with_tracker(
            &sd,
            player,
            &self.bookmarks,
            &self.hud_tracker,
            size,
            survival,
            &self.hud_avoid,
            out,
        )
    }

    /// 配方组导入/导出弹窗是否处于打开状态。
    pub fn preset_dialog_open(&self) -> bool {
        self.rail.preset_dialog_open()
    }

    /// 当前三栏手柄焦点所在栏位。
    pub fn focus_column(&self) -> FocusColumn {
        self.col_nav.column
    }

    /// 当前打开的无修饰键操作菜单（供测试核验）。
    pub fn pad_action_menu(&self) -> Option<&PadActionMenu> {
        self.col_nav.action_menu.as_ref()
    }

    /// 按 `BomSummary` 拓扑序在背包合成格中执行 `ChainMode` 配方组连锁合成（零修改服务端协议）。
    pub(crate) fn chain_craft_group(
        &mut self,
        group_id: &str,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let Some(group) = self.bookmarks.group(group_id).cloned() else {
            self.push_sound(UiSound::Denied);
            return vec![];
        };
        let mut actions = Vec::new();
        let mut crafted = false;
        let Screen::Inventory(screen) = &mut self.screen else {
            self.push_sound(UiSound::Denied);
            return actions;
        };
        actions.extend(screen.clear_grid(data, player));
        let book = FlowBook::new(data.items, data.recipes, self.dock.book.fluids());
        let pool = IngredientPool::from_player(data.items, player);
        let bom = solve_group(
            &book,
            data.items,
            &group,
            &self.bookmarks.preferred,
            &pool,
            BomOptions::default(),
        );
        for node in &bom.nodes {
            if node.runs == 0 {
                continue;
            }
            let Some(recipe) = node
                .recipe_id
                .as_deref()
                .and_then(|id| data.recipes.get(id))
            else {
                continue;
            };
            for _ in 0..node.runs.min(64) {
                if screen.fill_state(player, recipe) != Some(FillState::Ready) {
                    break;
                }
                actions.extend(screen.fill(data, player, recipe));
                actions.extend(screen.craft_result(data, player, true));
                crafted = true;
            }
        }
        self.push_sound(if crafted {
            UiSound::Click
        } else {
            UiSound::Denied
        });
        actions
    }

    /// 将指定物品的首选或首条合成格配方填入当前背包合成格（`max` 为真时批量填满）。
    pub(crate) fn fill_item_recipe(
        &mut self,
        item: mw_items::ItemId,
        max: bool,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let key = &data.items.get(item).key;
        let recipe = self
            .bookmarks
            .preferred
            .get(key)
            .and_then(|rid| data.recipes.get(rid))
            .or_else(|| {
                how_to_make(data.recipes, item, &player.inv)
                    .into_iter()
                    .find(|(r, _)| r.is_grid())
                    .map(|(r, _)| r)
            });
        let (Screen::Inventory(screen), Some(recipe)) = (&mut self.screen, recipe) else {
            self.push_sound(UiSound::Denied);
            return vec![];
        };
        if screen.fill_state(player, recipe) != Some(FillState::Ready) {
            self.push_sound(UiSound::Denied);
            return vec![];
        }
        let out = if max {
            screen.fill_max(data, player, recipe)
        } else {
            screen.fill(data, player, recipe)
        };
        self.dock.window.close();
        self.push_sound(UiSound::Click);
        out
    }

    /// 执行无修饰键弹出操作菜单中的选定条目。
    pub(crate) fn execute_pad_action(
        &mut self,
        act: PadQuickAction,
        data: &Data,
        player: &mut PlayerInv,
        machine: Option<&dyn MachineModel>,
    ) -> Vec<UiAction> {
        let item = self.hovered(data, player, machine);
        let active_gid = self
            .rail
            .active_group_id(&self.bookmarks)
            .map(str::to_owned)
            .or_else(|| self.bookmarks.groups.first().map(|g| g.id.clone()));
        match act {
            PadQuickAction::BookmarkItem => {
                let Some(id) = item else { return vec![] };
                let key = data.items.get(id).key.clone();
                let added = self.bookmarks.toggle_item(active_gid.as_deref(), &key);
                self.rail.push_sound(UiSound::Toggle(added));
                vec![UiAction::BookmarksChanged]
            }
            PadQuickAction::SaveRecipe | PadQuickAction::SaveChain => {
                let Some(id) = item else { return vec![] };
                let chain = act == PadQuickAction::SaveChain;
                if self
                    .rail
                    .save_item_recipe(&mut self.bookmarks, id, chain, data, &player.inv)
                {
                    vec![UiAction::BookmarksChanged]
                } else {
                    vec![]
                }
            }
            PadQuickAction::LookupRecipes => {
                if let Some(id) = item {
                    self.dock.show(id, DockMode::HowToMake);
                    self.push_sound(UiSound::Click);
                }
                vec![]
            }
            PadQuickAction::LookupUses => {
                if let Some(id) = item {
                    self.dock.show(id, DockMode::UsedFor);
                    self.push_sound(UiSound::Click);
                }
                vec![]
            }
            PadQuickAction::OpenBom => {
                if let Some(id) = item {
                    self.open_flow(data, &Res::Item(id));
                    self.push_sound(UiSound::Click);
                } else if let Some(gid) = active_gid {
                    if let Some(k) = self
                        .bookmarks
                        .group(&gid)
                        .and_then(|g| g.entries.first())
                        .map(|e| e.item_key())
                    {
                        if let Some(id) = data.items.id(k) {
                            self.open_flow(data, &Res::Item(id));
                            self.push_sound(UiSound::Click);
                        }
                    }
                }
                vec![]
            }
            PadQuickAction::FillOne | PadQuickAction::FillMax => {
                let Some(id) = item else { return vec![] };
                self.fill_item_recipe(id, act == PadQuickAction::FillMax, data, player)
            }
            PadQuickAction::ChainCraft => {
                let gid = active_gid.or_else(|| {
                    self.bookmarks
                        .groups
                        .iter()
                        .find(|g| g.mode == GroupMode::ChainMode)
                        .map(|g| g.id.clone())
                });
                match gid {
                    Some(g) => self.chain_craft_group(&g, data, player),
                    None => vec![],
                }
            }
            PadQuickAction::PinHud => {
                let gid = active_gid.or_else(|| {
                    self.bookmarks
                        .groups
                        .iter()
                        .find(|g| g.mode == GroupMode::ChainMode)
                        .map(|g| g.id.clone())
                });
                if gid.is_some_and(|g| self.rail.toggle_pin_hud(&mut self.bookmarks, &g)) {
                    vec![UiAction::BookmarksChanged]
                } else {
                    vec![]
                }
            }
            PadQuickAction::ExportPreset => {
                if let Some(g) = active_gid {
                    self.rail.open_export(&self.bookmarks, &g);
                }
                vec![]
            }
            PadQuickAction::ImportPreset => {
                self.rail.open_import();
                vec![]
            }
        }
    }
}
