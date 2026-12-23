//! 配方图鉴侧栏显隐开关（`Ctrl+O` 与边缘恢复按钮）及配方窗口填料辅助。

use mw_items::PlayerInv;

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::inventory_screen::fill::FillState;
use crate::lookup_dock::Placement;
use crate::pixel::arrow;
use crate::recipe_window::Page;
use crate::theme::TEXT;
use crate::ui::{Data, Screen, Ui};
use crate::ui_audio::UiSound;
use crate::widgets::{button_state, tooltip_lines, ButtonState};

const TOGGLE_SIZE: f32 = 22.0;
const EDGE: f32 = 4.0;

/// 配方窗口能用的空当：查询栏左边。
pub(crate) fn window_area(place: Placement, size: (f32, f32)) -> Rect {
    Rect::new(0.0, 0.0, place.rect.x - 4.0, size.1)
}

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
        if !self.overlay_hidden || self.raw_placement().is_none() {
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
        self.raw_placement()?;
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

    /// 背包或编码终端界面里本页每张卡的“摆进合成格”状态。
    pub(crate) fn fill_states(
        &self,
        data: &Data,
        player: &PlayerInv,
        page: &Page,
    ) -> Vec<Option<FillState>> {
        if matches!(self.screen, Screen::Pattern(_)) {
            let ready = |c: &crate::recipe_window::Card| {
                let known = data.recipes.get(c.recipe.as_ref()?);
                known.map(|_| FillState::Ready)
            };
            return page.cards.iter().map(ready).collect();
        }
        let Screen::Inventory(s) = &self.screen else {
            return Vec::new();
        };
        page.cards
            .iter()
            .map(|c| {
                let recipe = data.recipes.get(c.recipe.as_ref()?)?;
                s.fill_state(player, recipe)
            })
            .collect()
    }

    /// 把配方卡材料填入背包合成格或编码终端。
    pub(crate) fn fill_card(
        &mut self,
        page: &Page,
        i: usize,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let recipe = page.cards.get(i).and_then(|c| c.recipe.as_ref());
        let recipe = recipe.and_then(|id| data.recipes.get(id));
        if let (Screen::Pattern(s), Some(recipe)) = (&mut self.screen, recipe) {
            self.dock.window.close();
            return s.fill_recipe(recipe);
        }
        let (Screen::Inventory(s), Some(recipe)) = (&mut self.screen, recipe) else {
            return vec![];
        };
        if s.fill_state(player, recipe) != Some(FillState::Ready) {
            return vec![];
        }
        self.dock.window.close();
        s.fill(data, player, recipe)
    }
}
