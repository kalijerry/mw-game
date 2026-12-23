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

    /// 处理配方窗口的鼠标按下（含 `+` 按钮修饰键填料与右键菜单）。
    pub(crate) fn handle_window_press(
        &mut self,
        page: &Page,
        hit: Option<Hit>,
        ev: &UiEvent,
        at: (f32, f32),
        data: &Data,
        player: &PlayerInv,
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
                let mode = crate::bookmark_rail::craft_btn::mode_from_mods(mods);
                return self.trigger_recipe_chain(page, i, mode, data, player);
            }
            Some(Hit::Plus(i)) if uses && matches!(self.screen, Screen::Inventory(_)) => {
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
        let (close, actions) = fill_card_action(&mut self.screen, page, i, mode, data, player);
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
        use crate::bookmark_rail::craft_btn::{plan_for_entry, plan_for_group, screen_tier};
        let tier = screen_tier(&self.screen);
        let res = match trigger {
            crate::bookmark_rail::RailChainTrigger::Group { group_id, mode } => {
                let Some(group) = self.bookmarks.group(&group_id) else {
                    return vec![];
                };
                plan_for_group(group, &self.bookmarks, data, player, tier, mode)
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
                plan_for_entry(g, e, &self.bookmarks, data, player, tier, mode)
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
        let res = crate::bookmark_rail::craft_btn::plan_for_recipe(
            recipe,
            &self.bookmarks,
            data,
            player,
            tier,
            mode,
        );
        let actions = self.finish_chain_trigger(res);
        if !actions.is_empty() {
            self.dock.window.close();
        }
        actions
    }

    pub(crate) fn trigger_flow_chain(
        &mut self,
        item_key: &str,
        count: u64,
        mode: mw_items::craft_plan::ChainModeKind,
        reuse_held: bool,
        data: &Data,
        player: &PlayerInv,
    ) -> Vec<UiAction> {
        let book = mw_items::flow::FlowBook::new(data.items, data.recipes, &[]);
        let snap = mw_items::fill_plan::FillSnapshot::from_player(player, &[]);
        let tier = crate::bookmark_rail::craft_btn::screen_tier(&self.screen);
        let targets = [mw_items::bom::BomTarget::new(item_key, count.max(1))];
        let res = mw_items::craft_plan::plan_chain_targets(
            &book,
            data.items,
            data.recipes,
            &snap,
            &targets,
            &self.bookmarks.preferred,
            tier,
            mode,
            reuse_held,
            &mw_items::bom::BomRules::default(),
        );
        self.finish_chain_trigger(res)
    }

    fn finish_chain_trigger(
        &mut self,
        res: Result<mw_items::craft_plan::CraftPlan, mw_items::craft_plan::PreflightError>,
    ) -> Vec<UiAction> {
        match res {
            Ok(plan) if !plan.steps.is_empty() => {
                self.rail.push_sound(UiSound::Click);
                vec![UiAction::ChainCraft(plan.to_spec(Vec::new()))]
            }
            Ok(plan) if !plan.blocked_machine_steps.is_empty() => {
                self.rail.push_sound(UiSound::Denied);
                self.rail
                    .set_notice(crate::i18n::tr("ui.chain.err.station"));
                vec![]
            }
            Ok(_) => {
                self.rail.push_sound(UiSound::Denied);
                self.rail.set_notice(crate::i18n::tr("ui.chain.err.empty"));
                vec![]
            }
            Err(err) => {
                self.rail.push_sound(UiSound::Denied);
                let msg = crate::bookmark_rail::craft_btn::format_preflight_error(&err);
                self.rail.set_notice(msg);
                vec![]
            }
        }
    }
}
