//! 背包面板的格子容器：只有玩家背包一块。

use mw_items::player::HOTBAR;
use mw_items::{Cursor, Inventory, ItemRegistry, PlayerInv};

use crate::slots::{Containers, Region, Target};

pub(super) struct Main<'a>(pub(super) &'a mut PlayerInv);

impl Containers for Main<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.0.inv, &mut self.0.cursor)),
            Region::Off => Some((&mut self.0.off, &mut self.0.cursor)),
            _ => None,
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.0.cursor
    }

    // 主背包与快捷栏互相挪。
    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        let to = if t.index < HOTBAR {
            HOTBAR..self.0.inv.len()
        } else {
            0..HOTBAR
        };
        mw_items::transfer::quick_move_within(reg, &mut self.0.inv, t.index, to);
    }

    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}
