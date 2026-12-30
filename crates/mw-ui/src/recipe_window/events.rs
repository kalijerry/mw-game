//! 配方窗口的点击与按键。

use super::actions::{hit_card_actions, CardAction};
use super::layout::{layout, Layout};
use super::sources::is_pseudo;
use super::{Cell, Page, RecipeWindow, Target};
use crate::draw::Rect;
use crate::ui_audio::UiSound;

/// 指针下的东西。
pub(crate) enum Hit {
    Back,
    Forward,
    Close,
    Tab(usize),
    StationTitle,
    Category(i32),
    Page(i32),
    Cell(Cell),
    Recovery,
    /// 第几张卡的“一键连锁合成”。
    Chain(usize),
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
    if page.recovery.is_some() && on(l.recovery) {
        return Some(Hit::Recovery);
    }
    if on(l.flow) {
        return Some(Hit::Flow);
    }
    if on(l.back) {
        return Some(Hit::Back);
    }
    if on(l.forward) {
        return Some(Hit::Forward);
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
    if on(l.title_strip) {
        return Some(Hit::StationTitle);
    }
    for (i, card) in l.cards.iter().enumerate() {
        let has_recipe = page.cards.get(i).is_some_and(|c| c.recipe.is_some());
        if let Some(act) = hit_card_actions(card.rect, has_recipe, at) {
            return Some(match act {
                CardAction::SaveRecipe => Hit::SaveRecipe(i),
                CardAction::SaveChain => Hit::SaveChain(i),
            });
        }
        if has_recipe && on(card.chain) {
            return Some(Hit::Chain(i));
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

    /// 返回当前窗口的工位标题矩形与后退/前进按钮矩形（用于测试与无障碍定位）。
    pub fn header_rects(&self, area: Rect, page: &Page) -> (Rect, Rect, Rect) {
        let l = layout(area, page);
        (l.back, l.forward, l.title_strip)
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
                self.push_sound(UiSound::Back);
            }
            Hit::Forward => {
                let moved = self.go_forward();
                self.push_sound(if moved {
                    UiSound::Click
                } else {
                    UiSound::Denied
                });
            }
            Hit::Close => {
                self.close();
                self.push_sound(UiSound::Back);
            }
            Hit::Tab(i) => {
                if *i != page.category {
                    self.set_category(*i);
                    self.push_sound(UiSound::Tab);
                } else if let Some(station) = page.categories.get(*i).filter(|s| !is_pseudo(s)) {
                    let target = Target::Station {
                        station: station.clone(),
                    };
                    if self.target() != Some(&target) {
                        self.open(target);
                        self.push_sound(UiSound::Click);
                    }
                }
            }
            Hit::StationTitle => {
                let station = page.station();
                if !station.is_empty() && !is_pseudo(station) {
                    let target = Target::Station {
                        station: station.to_owned(),
                    };
                    if self.target() != Some(&target) {
                        self.open(target);
                        self.push_sound(UiSound::Click);
                    }
                }
            }
            Hit::Category(step) => {
                self.step_category(*step, page.categories.len());
                self.push_sound(if page.categories.len() > 1 {
                    UiSound::Tab
                } else {
                    UiSound::Denied
                });
            }
            Hit::Page(step) => {
                self.step_page(*step, page.pages);
                self.push_sound(if page.pages > 1 {
                    UiSound::Tab
                } else {
                    UiSound::Denied
                });
            }
            Hit::Cell(c) => {
                self.follow(c, uses);
                self.push_sound(UiSound::Click);
            }
            Hit::Recovery => {
                if let Some(route) = page.recovery.filter(|route| !route.active) {
                    self.open_recovery(route.item);
                    self.push_sound(UiSound::Click);
                }
            }
            Hit::Flow => self.push_sound(UiSound::Click),
            Hit::Chain(_) | Hit::Plus(_) | Hit::SaveRecipe(_) | Hit::SaveChain(_) | Hit::Body => {}
        }
    }
}
