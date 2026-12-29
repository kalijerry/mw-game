//! 背包界面的格子容器适配层（实现 [`Containers`] 转发到 [`PlayerInv`] 各区）。

use mw_items::player::HOTBAR;
use mw_items::transfer::quick_move_within;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

use crate::slots::{Containers, Region, Target, FILTER_MODE, FILTER_STRIDE, FILTER_SWITCH};

pub(super) struct Ctx<'a> {
    pub(super) reg: &'a ItemRegistry,
    pub(super) spill: Vec<ItemStack>,
    pub(super) player: &'a mut PlayerInv,
    pub(super) dim: usize,
    pub(super) recipes: &'a RecipeRegistry,
}

impl Containers for Ctx<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player.inv, &mut self.player.cursor)),
            Region::Grid => Some((&mut self.player.grid, &mut self.player.cursor)),
            Region::Upgrade => Some((&mut self.player.upgrades, &mut self.player.cursor)),
            Region::Back => Some((&mut self.player.back, &mut self.player.cursor)),
            Region::Off => Some((&mut self.player.off, &mut self.player.cursor)),
            Region::Pack => Some((&mut self.player.pack, &mut self.player.cursor)),
            Region::Trinket => Some((&mut self.player.trinkets, &mut self.player.cursor)),
            Region::Armor => Some((&mut self.player.armor, &mut self.player.cursor)),
            _ => None,
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.player.cursor
    }

    fn allows(&self, t: Target, item: ItemId) -> bool {
        match t.region {
            Region::Result | Region::PackUpgrade | Region::PackFilter => false,
            Region::Upgrade => self.player.upgrade_allows(self.reg, t.index, item),
            Region::Back => self.player.back_allows(self.reg, item),
            Region::Pack => self.player.pack_allows(self.reg, item),
            Region::Trinket => self.player.trinket_allows(self.reg, t.index, item),
            Region::Armor => self.player.armor_allows(self.reg, t.index, item),
            _ => true,
        }
    }

    fn click_slot(&mut self, reg: &ItemRegistry, t: Target) -> bool {
        match t.region {
            Region::Trinket => {
                self.player.click_trinket(reg, t.index);
                true
            }
            Region::Armor => {
                self.player.click_armor(reg, t.index);
                true
            }
            Region::PackUpgrade => {
                self.player.click_upgrade(reg, t.index);
                true
            }
            Region::PackFilter => {
                let (at, cell) = (t.index / FILTER_STRIDE, t.index % FILTER_STRIDE);
                let button = match cell {
                    FILTER_MODE => 1,
                    FILTER_SWITCH => 2,
                    _ => 0,
                };
                self.player.config_upgrade(reg, at, cell, button);
                true
            }
            _ => false,
        }
    }

    fn changed(&mut self) {
        self.spill.extend(self.player.sync(self.reg));
    }

    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        match t.region {
            Region::Player => {
                if self.player.equip(reg, t.index)
                    || self.player.wear_armor(reg, t.index)
                    || self.player.wear_trinket(reg, t.index)
                {
                    return;
                }
                let to = if t.index < HOTBAR {
                    HOTBAR..self.player.inv.len()
                } else {
                    0..HOTBAR
                };
                quick_move_within(reg, &mut self.player.inv, t.index, to);
            }
            Region::Upgrade | Region::Back | Region::Pack | Region::Off => {
                let inv = match t.region {
                    Region::Upgrade => &mut self.player.upgrades,
                    Region::Back => &mut self.player.back,
                    Region::Off => &mut self.player.off,
                    _ => &mut self.player.pack,
                };
                if let Some(s) = inv.get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    inv.set(t.index, rest);
                }
            }
            Region::Trinket => self.player.unequip_trinket(reg, t.index),
            Region::Armor => self.player.unequip_armor(reg, t.index),
            Region::PackUpgrade => {
                self.player.take_upgrade(reg, t.index);
            }
            Region::PackFilter => {
                self.click_slot(reg, t);
            }
            Region::Grid => {
                if let Some(s) = self.player.grid.get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    self.player.grid.set(t.index, rest);
                }
            }
            _ => {}
        }
    }

    fn take_result(&mut self, reg: &ItemRegistry, all: bool) {
        let mut grid = self.player.grid_view(self.dim);
        if all {
            grid.craft_all_into(reg, self.recipes, &mut self.player.inv);
            self.player.set_grid_view(&grid);
            return;
        }
        let Some(out) = grid.preview_with(reg, self.recipes) else {
            return;
        };
        let cur = &mut self.player.cursor;
        let fits = match cur.0 {
            None => true,
            Some(c) => c.same_kind(&out) && c.count + out.count <= reg.max_stack(c.item),
        };
        if fits {
            grid.craft_once(reg, self.recipes);
            self.player.set_grid_view(&grid);
            let cur = &mut self.player.cursor;
            cur.0 = Some(ItemStack {
                count: cur.0.map_or(0, |c| c.count) + out.count,
                ..out
            });
        }
    }
}
