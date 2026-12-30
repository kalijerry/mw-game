//! 离原点很远时，箱子存档读回、按位置查找和漏斗搬运要和原点处一样（Issue #2474）。

mod common;

use common::*;
use mw_items::ItemStack;
use mw_mod_containers::hopper::{
    hopper_stage_with_output, step_hoppers, HopperWorld, HOPPER_BLOCKS, HOPPER_SLOTS,
};
use mw_mod_containers::{commit, Containers, Intent, Kind};
use mw_runtime::{from_i64, shift, Coord};

fn far() -> impl Iterator<Item = Coord> {
    [
        0,
        2_000_000_000,
        (1 << 31) + 4096,
        -(1 << 31) - 4096,
        99_900_000_000,
        -99_900_000_000,
    ]
    .into_iter()
    .filter_map(from_i64)
}

struct Boxes<'a> {
    state: &'a mut Containers,
    hopper: [Coord; 3],
}

impl HopperWorld for Boxes<'_> {
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
        if pos == self.hopper {
            return Some(HOPPER_BLOCKS[4]);
        }
        self.state.get(pos).map(|_| "base:chest")
    }
    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        let chest = self.state.get(pos)?;
        Some(chest.slots().to_vec())
    }
    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
        self.state.set_slots(pos, slots);
    }
    fn allows(&self, _: [Coord; 3], _: [Coord; 3]) -> bool {
        true
    }
}

#[test]
fn chests_round_trip_far_from_the_origin() {
    for x in far() {
        let pos = [x, 64, -x];
        let mut c = Containers::new(items());
        let create = Intent::Create {
            pos,
            kind: Kind::Chest,
            slots: 3,
        };
        run(&mut c, &create).unwrap();
        let bytes = c.encode().unwrap();
        let back = Containers::decode(&bytes, items()).unwrap();
        assert!(back.get(pos).is_some(), "{x}");
        assert_eq!(back.encode().unwrap(), bytes, "{x}");
        assert!(back.get(shift(pos, [1, 0, 0])).is_none(), "{x}");
    }
}

#[test]
fn a_hopper_moves_items_down_far_from_the_origin() {
    for x in far() {
        let hopper = [x, 64, -x];
        let above = shift(hopper, [0, 1, 0]);
        let below = shift(hopper, [0, -1, 0]);
        let table = items();
        let stone = table.id("stone").expect("测试物品表里有石");
        let mut c = Containers::new(table.clone());
        c.set_slots(above, vec![Some(ItemStack::new(stone, 1))]);
        c.set_slots(hopper, vec![None]);
        c.set_slots(below, vec![None]);
        for _ in 0..2 {
            let mut world = Boxes {
                state: &mut c,
                hopper,
            };
            step_hoppers(&mut world, &[hopper], &table);
        }
        let count = |p| c.get(p).and_then(|b| b.slots()[0]).map_or(0, |s| s.count);
        assert_eq!(
            [count(above), count(hopper), count(below)],
            [0, 0, 1],
            "{x}"
        );
    }
}

/// 远坐标站点只在漏斗未被信号停住、邻块已加载并且有空位时预留一件。
#[test]
fn far_output_is_reserved_once_and_only_visible_after_commit() {
    for x in far() {
        let hopper = [x, 64, -x];
        let above = shift(hopper, [0, 1, 0]);
        let table = items();
        let one = ItemStack::new(table.id("gear").unwrap(), 1);
        let mut state = Containers::new(table);
        state.set_slots(hopper, vec![None; HOPPER_SLOTS]);
        for (loaded, halted) in [(false, false), (true, true), (true, false)] {
            let name = |pos| match pos {
                p if p == hopper => Some(HOPPER_BLOCKS[4]),
                p if p == above && loaded => Some("test:output"),
                _ => None,
            };
            let mut reserved = 0;
            let stage =
                hopper_stage_with_output(&state, name, |_| halted, &[], None, &mut |pos, fits| {
                    assert_eq!(pos, above);
                    assert!(fits(one));
                    reserved += 1;
                    Some(one)
                });
            assert_eq!(reserved, u32::from(loaded && !halted));
            assert_eq!(state.get(hopper).unwrap().slots()[0], None);
            commit(&mut state, stage, 0);
        }
        assert_eq!(state.get(hopper).unwrap().slots()[0], Some(one));
    }
}
