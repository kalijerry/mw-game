//! 配方图鉴侧栏显隐开关（`Ctrl+O` 与边缘恢复按钮）及配方窗口填料辅助。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, Modifiers, UiEvent};
use crate::inventory_screen::fill::{fill_card_action, mode_for_press};
use crate::pixel::arrow;
use crate::recipe_window::{Hit, Page};
use crate::theme::TEXT;
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;
use crate::widgets::{button_state, tooltip_lines, ButtonState};

const TOGGLE_SIZE: f32 = 22.0;
const EDGE: f32 = 4.0;

impl Ui {
    /// 左右配方图鉴侧栏当前是否处于隐藏态。
    pub fn overlay_hidden(&self) -> bool {
        self.overlay_hidden
    }

    /// 设置左右配方图鉴侧栏的隐藏态；隐藏时会收起配方窗口与搜索焦点。
    pub fn set_overlay_hidden(&mut self, hidden: bool) {
        self.overlay_hidden = hidden;
        if hidden {
            self.dock.focus = false;
            self.dock.toolbar.history_open = false;
            self.dock.window.close();
        }
    }

    /// 切换左右配方图鉴侧栏显隐，返回切换后的 `overlay_hidden` 状态。
    pub fn toggle_overlay(&mut self) -> bool {
        let next = !self.overlay_hidden;
        self.set_overlay_hidden(next);
        next
    }

    /// 图鉴侧栏被隐藏时，在屏幕右上边缘提供一键恢复按钮的点击区域。
    pub fn overlay_toggle_rect(&self) -> Option<Rect> {
        if !self.overlay_hidden || self.raw_layout_3col().is_none() {
            return None;
        }
        Some(Rect::new(
            self.size.0 - TOGGLE_SIZE - EDGE,
            EDGE,
            TOGGLE_SIZE,
            TOGGLE_SIZE,
        ))
    }

    /// 处理 `Ctrl+O` 热键与隐藏态边缘恢复按钮点击；未命中返回 `None`。
    pub(crate) fn handle_overlay_toggle(&mut self, ev: &UiEvent) -> Option<Vec<UiAction>> {
        self.raw_layout_3col()?;
        if let UiEvent::Move { x, y } = *ev {
            self.dock.pointer = (x, y);
            return None;
        }
        if let Some((Key::ToggleRecipeOverlay, _)) = ev.key_info() {
            if !self.dock.focus {
                let hidden = self.toggle_overlay();
                self.push_sound(UiSound::Toggle(!hidden));
                return Some(vec![]);
            }
        }
        let btn = self.overlay_toggle_rect()?;
        let (x, y) = self.dock.pointer;
        if btn.contains(x, y) {
            if let Some((Button::Left, _)) = ev.press_info() {
                self.set_overlay_hidden(false);
                self.push_sound(UiSound::Toggle(true));
                return Some(vec![]);
            }
            if matches!(ev, UiEvent::Release { .. } | UiEvent::DoubleClick { .. }) {
                return Some(vec![]);
            }
        }
        None
    }

    /// 当图鉴侧栏被隐藏时，在边缘绘制小图鉴恢复图标与悬停提示。
    pub(crate) fn draw_overlay_restore(&self, out: &mut DrawList) {
        let Some(btn) = self.overlay_toggle_rect() else {
            return;
        };
        let (x, y) = self.dock.pointer;
        let hover = btn.contains(x, y);
        out.set_look(self.settings.look());
        button_state(
            out,
            btn,
            "",
            ButtonState {
                hover,
                ..ButtonState::default()
            },
        );
        let fg = out.look.text(TEXT);
        arrow(out, btn, false, fg);
        if hover {
            let tip = crate::i18n::tr("ui.lookup.overlay_show");
            tooltip_lines(out, &[&tip], x, y, self.size);
        }
    }

    /// 处理配方窗口的鼠标按下（含 `+` 按钮修饰键填料、机器选配方与右键菜单）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn handle_window_press<'m>(
        &mut self,
        page: &Page,
        hit: Option<Hit>,
        ev: &UiEvent,
        at: (f32, f32),
        data: &Data,
        full_recipes: &mw_items::RecipeRegistry,
        player: &PlayerInv,
        machine: Option<&mut (dyn crate::machine::MachineModel + 'm)>,
    ) -> Vec<UiAction> {
        self.dock.focus = false;
        let (button, mods) = ev.press_info().unwrap_or((Button::Left, Modifiers::NONE));
        if let Some((card, mode)) = self.dock.window.hit_plus_menu(self.size, at) {
            self.dock.window.plus_menu = None;
            return self.apply_fill_card(page, card, mode, data, player);
        }
        self.dock.window.plus_menu = None;
        let uses = button == Button::Right;
        match hit {
            Some(Hit::Chain(i)) => {
                if matches!(self.screen, Screen::Machine(_)) {
                    return vec![];
                }
                let mode = crate::bookmark_rail::craft_btn::mode_from_mods(mods);
                return self.trigger_recipe_chain(page, i, mode, data, player);
            }
            Some(Hit::Plus(i)) if matches!(self.screen, Screen::Machine(_)) => {
                if !uses {
                    if let (Some(card), Some(m)) = (page.cards.get(i), machine) {
                        if let Some(id) = m.recipes().and_then(|pick| {
                            crate::machine_recipe::match_card(full_recipes, card, &pick)
                        }) {
                            m.choose_recipe(Some(id));
                            self.dock.window.close();
                            self.dock.push_sound(UiSound::Click);
                        }
                    }
                }
                return vec![];
            }
            Some(Hit::Plus(i))
                if uses && matches!(self.screen, Screen::Inventory(_) | Screen::Vault(_)) =>
            {
                self.dock.window.plus_menu = Some((i, at));
            }
            Some(Hit::Plus(i)) => {
                let mode =
                    mode_for_press(button, mods).unwrap_or(mw_items::fill_plan::FillMode::Once);
                return self.apply_fill_card(page, i, mode, data, player);
            }
            Some(Hit::SaveRecipe(i)) => return self.bookmark_card(page, i, false, data),
            Some(Hit::SaveChain(i)) => return self.bookmark_card(page, i, true, data),
            Some(Hit::Flow) => {
                self.dock.push_sound(UiSound::Click);
                self.open_flow_from_window(data);
            }
            Some(hit) => self.dock.window.act(&hit, uses, page),
            None => {
                self.dock.window.close();
                self.dock.push_sound(UiSound::Back);
            }
        }
        vec![]
    }

    /// 把配方卡材料按模式填入背包合成格或编码终端。
    pub(crate) fn apply_fill_card(
        &mut self,
        page: &Page,
        i: usize,
        mode: mw_items::fill_plan::FillMode,
        data: &Data,
        player: &PlayerInv,
    ) -> Vec<UiAction> {
        let extra = self.extra_container_snaps(data.items);
        let (close, actions) =
            fill_card_action(&mut self.screen, page, i, mode, data, player, &extra);
        if close {
            self.dock.window.close();
        }
        actions
    }

    pub(crate) fn trigger_rail_chain(
        &mut self,
        trigger: crate::bookmark_rail::RailChainTrigger,
        data: &Data,
        player: &PlayerInv,
    ) -> Vec<UiAction> {
        use crate::bookmark_rail::craft_btn::{
            plan_for_entry_with, plan_for_group_with, screen_tier,
        };
        let tier = screen_tier(&self.screen);
        let extra = self.extra_container_snaps(data.items);
        let res = match trigger {
            crate::bookmark_rail::RailChainTrigger::Group { group_id, mode } => {
                let Some(group) = self.bookmarks.group(&group_id) else {
                    return vec![];
                };
                plan_for_group_with(group, &self.bookmarks, data, player, &extra, tier, mode)
            }
            crate::bookmark_rail::RailChainTrigger::Entry {
                group_id,
                entry_idx,
                mode,
            } => {
                let Some((g, e)) = self
                    .bookmarks
                    .group(&group_id)
                    .and_then(|g| g.entries.get(entry_idx).map(|e| (g, e)))
                else {
                    return vec![];
                };
                plan_for_entry_with(g, e, &self.bookmarks, data, player, &extra, tier, mode)
            }
        };
        self.finish_chain_trigger(res)
    }

    pub(crate) fn trigger_recipe_chain(
        &mut self,
        page: &Page,
        i: usize,
        mode: mw_items::craft_plan::ChainModeKind,
        data: &Data,
        player: &PlayerInv,
    ) -> Vec<UiAction> {
        let Some(recipe) = page
            .cards
            .get(i)
            .and_then(|c| c.recipe.as_deref())
            .and_then(|id| data.recipes.get(id))
        else {
            return vec![];
        };
        let tier = crate::bookmark_rail::craft_btn::screen_tier(&self.screen);
        let extra = self.extra_container_snaps(data.items);
        let res = crate::bookmark_rail::craft_btn::plan_for_recipe_with(
            recipe,
            &self.bookmarks,
            data,
            player,
            &extra,
            tier,
            mode,
        );
        let actions = self.finish_chain_trigger(res);
        if !actions.is_empty() {
            self.dock.window.close();
        }
        actions
    }
}
