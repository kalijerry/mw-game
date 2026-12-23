//! 配方窗口的点击与按键。

use super::actions::{hit_card_actions, CardAction};
use super::layout::{layout, Layout};
use super::{Cell, Page, RecipeWindow, Target};
use crate::draw::Rect;

/// 指针下的东西。
pub(crate) enum Hit {
    Back,
    Close,
    Tab(usize),
    Category(i32),
    Page(i32),
    Cell(Cell),
    /// 第几张卡的“摆进合成格”。
    Plus(usize),
    /// 第几张卡头部的“收藏配方”星标按钮。
    SaveRecipe(usize),
    /// 第几张卡头部的“收藏工艺链”链条按钮。
    SaveChain(usize),
    /// 打开生产流程图。
    Flow,
    /// 窗口里的空白处。
    Body,
}

pub(crate) fn hit(l: &Layout, page: &Page, at: (f32, f32)) -> Option<Hit> {
    let on = |r: Rect| r.contains(at.0, at.1);
    if on(l.flow) {
        return Some(Hit::Flow);
    }
    if on(l.back) {
        return Some(Hit::Back);
    }
    if on(l.close) {
        return Some(Hit::Close);
    }
    if let Some(&(i, _)) = l.tabs.iter().find(|(_, r)| on(*r)) {
        return Some(Hit::Tab(i));
    }
    for (r, hit) in [
        (l.title.0, Hit::Category(-1)),
        (l.title.1, Hit::Category(1)),
        (l.pager.0, Hit::Page(-1)),
        (l.pager.1, Hit::Page(1)),
    ] {
        if on(r) {
            return Some(hit);
        }
    }
    for (i, card) in l.cards.iter().enumerate() {
        let has_recipe = page.cards.get(i).is_some_and(|c| c.recipe.is_some());
        if let Some(act) = hit_card_actions(card.rect, has_recipe, at) {
            return Some(match act {
                CardAction::SaveRecipe => Hit::SaveRecipe(i),
                CardAction::SaveChain => Hit::SaveChain(i),
            });
        }
        if on(card.plus) {
            return Some(Hit::Plus(i));
        }
        if let Some((_, c)) = card.cells.iter().find(|(r, c)| on(*r) && *c != Cell::Empty) {
            return Some(Hit::Cell(c.clone()));
        }
    }
    on(l.bounds()).then_some(Hit::Body)
}

impl RecipeWindow {
    pub(crate) fn hit(&self, area: Rect, page: &Page, at: (f32, f32)) -> Option<Hit> {
        hit(&layout(area, page), page, at)
    }

    /// 返回指针悬停在哪一张配方卡上（供 `Shift+A` / `Ctrl+Shift+A` 定位锁定配方）。
    pub(crate) fn hovered_card(&self, area: Rect, page: &Page, at: (f32, f32)) -> Option<usize> {
        layout(area, page)
            .cards
            .iter()
            .position(|c| c.rect.contains(at.0, at.1))
    }

    /// 查卡片里的一格：`uses` 为真看它能用来做什么。
    pub(crate) fn follow(&mut self, cell: &Cell, uses: bool) {
        match cell {
            Cell::Empty => {}
            Cell::Item { stack, .. } => self.open(Target::Item {
                item: stack.item,
                uses,
            }),
            Cell::Fluid { key, .. } => self.open(Target::Fluid {
                key: key.clone(),
                uses,
            }),
        }
    }

    /// 点击的效果；“摆进合成格”由外层处理。
    pub(crate) fn act(&mut self, hit: &Hit, uses: bool, page: &Page) {
        match hit {
            Hit::Back => {
                self.go_back();
                self.push_sound(crate::ui_audio::UiSound::Back);
            }
            Hit::Close => {
                self.close();
                self.push_sound(crate::ui_audio::UiSound::Back);
            }
            Hit::Tab(i) => {
                if *i != page.category {
                    self.set_category(*i);
                    self.push_sound(crate::ui_audio::UiSound::Tab);
                }
            }
            Hit::Category(step) => {
                self.step_category(*step, page.categories.len());
                self.push_sound(if page.categories.len() > 1 {
                    crate::ui_audio::UiSound::Tab
                } else {
                    crate::ui_audio::UiSound::Denied
                });
            }
            Hit::Page(step) => {
                self.step_page(*step, page.pages);
                self.push_sound(if page.pages > 1 {
                    crate::ui_audio::UiSound::Tab
                } else {
                    crate::ui_audio::UiSound::Denied
                });
            }
            Hit::Cell(c) => {
                self.follow(c, uses);
                self.push_sound(crate::ui_audio::UiSound::Click);
            }
            Hit::Flow => self.push_sound(crate::ui_audio::UiSound::Click),
            Hit::Plus(_) | Hit::SaveRecipe(_) | Hit::SaveChain(_) | Hit::Body => {}
        }
    }
}
