//! 便携折叠储物箱防套娃、漏斗互通、比较器读数、发射器放置与个人绑定箱守恒测试。

use std::sync::Arc;

use mw_items::{BoundChest, Inventory, ItemRegistry, ItemStack, PORTABLE_BOX_SLOTS};
use mw_mod_containers::hopper::{port, step_hoppers, HopperWorld, Port};
use mw_mod_containers::portable::{
    bound_chest_break_drops, comparator_level, dispenser_place_box, pack_box_item,
    transfer_bound_chest, unpack_box_item,
};
use mw_mod_containers::{
    lock_slots, Chest, ContainersDomain, ContainersRead, Dir, Intent, PORTABLE_FLAG,
};
use mw_runtime::action::{Domain, ResKey};
use mw_runtime::Coord;

fn reg() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
                {"key":"stone","name":"石头","category":"block","max_stack":64},
                {"key":"portable_box","name":"便携折叠储物箱","category":"block","max_stack":1},
                {"key":"portable_box_red","name":"红色便携折叠储物箱","category":"block","max_stack":1},
                {"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,
                 "tool":{"kind":"pickaxe","tier":2,"speed_pct":400,"max_durability":100}}
            ]}"#,
        )
        .unwrap(),
    )
}

fn stack(r: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(r.id(key).unwrap(), count)
}

struct SingleView {
    pos: [Coord; 3],
    chest: Chest,
    items: Arc<ItemRegistry>,
}

impl ContainersRead for SingleView {
    fn chest(&self, pos: [Coord; 3]) -> Option<&Chest> {
        (pos == self.pos).then_some(&self.chest)
    }

    fn access(&self, _pos: [Coord; 3]) -> Option<&mw_mod_containers::Access> {
        None
    }

    fn rev(&self, _pos: [Coord; 3]) -> u64 {
        0
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        Some(self.items.max_stack(self.items.id(item)?))
    }
}

struct TestHopperWorld {
    blocks: std::collections::BTreeMap<[Coord; 3], &'static str>,
    slots: std::collections::BTreeMap<[Coord; 3], Vec<Option<ItemStack>>>,
}

impl HopperWorld for TestHopperWorld {
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
        self.blocks.get(&pos).copied()
    }

    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        self.slots.get(&pos).cloned()
    }

    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
        self.slots.insert(pos, slots);
    }

    fn allows(&self, _hopper: [Coord; 3], _target: [Coord; 3]) -> bool {
        true
    }
}

#[test]
fn portable_box_blocks_nesting_in_domain_and_hopper() {
    let items = reg();
    let pos: [Coord; 3] = [1_000_000_000_000, 64, -2_000_000_000_000];
    let chest = Chest::new(PORTABLE_BOX_SLOTS, items.clone()).with_portable(true);
    assert_eq!(chest.cap_word(), PORTABLE_FLAG);
    assert_eq!(lock_slots("base:portable_box_red"), Some(27));
    assert_eq!(lock_slots("base:bound_chest"), None);

    let view = SingleView {
        pos,
        chest,
        items: items.clone(),
    };
    let put_box = Intent::Transfer {
        pos,
        slot: 0,
        count: 1,
        dir: Dir::FromPlayer,
        key: ResKey::plain("portable_box_red"),
        expect: None,
    };
    assert!(ContainersDomain::check(&view, &put_box).is_err());

    let put_stone = Intent::Transfer {
        pos,
        slot: 0,
        count: 10,
        dir: Dir::FromPlayer,
        key: ResKey::plain("stone"),
        expect: None,
    };
    assert!(ContainersDomain::check(&view, &put_stone).is_ok());

    let put_batch = Intent::Put {
        pos,
        stacks: vec![(ResKey::plain("portable_box"), 1)],
        expect: None,
    };
    assert!(ContainersDomain::check(&view, &put_batch).is_err());

    // 漏斗支持便携箱并拒绝把便携箱搬入便携箱。
    assert_eq!(port("base:portable_box_red"), Some(Port::Store));
    let mut w = TestHopperWorld {
        blocks: Default::default(),
        slots: Default::default(),
    };
    let hopper_pos = [0, 65, 0];
    let box_pos = [0, 64, 0];
    w.blocks.insert(hopper_pos, "base:hopper_floor");
    w.blocks.insert(box_pos, "base:portable_box_red");
    w.slots.insert(
        hopper_pos,
        vec![
            Some(stack(&items, "portable_box", 1)),
            Some(stack(&items, "stone", 2)),
            None,
            None,
            None,
        ],
    );
    w.slots.insert(box_pos, vec![None; PORTABLE_BOX_SLOTS]);
    assert!(step_hoppers(&mut w, &[hopper_pos], &items));
    assert_eq!(
        w.slots[&hopper_pos][0],
        Some(stack(&items, "portable_box", 1))
    );
    assert_eq!(w.slots[&hopper_pos][1], Some(stack(&items, "stone", 1)));
    assert_eq!(w.slots[&box_pos][0], Some(stack(&items, "stone", 1)));
}

#[test]
fn comparator_pack_unpack_and_dispenser_work_accurately() {
    let items = reg();
    let mut slots = vec![None; PORTABLE_BOX_SLOTS];
    assert_eq!(comparator_level(&slots, &items), 0);

    slots[0] = Some(stack(&items, "stone", 1));
    assert_eq!(comparator_level(&slots, &items), 1);

    for slot in slots.iter_mut() {
        *slot = Some(stack(&items, "stone", 64));
    }
    assert_eq!(comparator_level(&slots, &items), 15);

    let worn = items
        .damage_tool(stack(&items, "iron_pick", 1), 15)
        .unwrap();
    slots[3] = Some(worn);
    let packed = pack_box_item(&items, "base:portable_box_red", &slots).unwrap();
    assert_eq!(dispenser_place_box(&items, packed, false).unwrap(), None);
    let (block, unpacked) = dispenser_place_box(&items, packed, true).unwrap().unwrap();
    assert_eq!(block, "base:portable_box_red");
    assert_eq!(items.tool_durability(unpacked[3].unwrap()), Some((85, 100)));
    assert_eq!(
        unpack_box_item(&items, packed).unwrap()[0],
        Some(stack(&items, "stone", 64))
    );
}

#[test]
fn bound_chest_drops_and_transfers_conserve_items() {
    let items = reg();
    assert_eq!(bound_chest_break_drops(true), vec![("bound_chest", 1)]);
    assert_eq!(bound_chest_break_drops(false), vec![("cooled_basalt", 8)]);

    let mut inv = Inventory::new(2);
    inv.set(0, Some(stack(&items, "stone", 50)));
    let mut bound = BoundChest::new();
    // 增容核打开也不应把超基础上限的数据带进个人绑定箱。
    items.set_stack_factor(2);
    assert_eq!(
        transfer_bound_chest(&items, &mut bound, &mut inv, (0, 0), 30, false),
        Ok(30)
    );
    assert_eq!(inv.get(0), Some(stack(&items, "stone", 20)));
    assert_eq!(bound.inventory().get(0), Some(stack(&items, "stone", 30)));
    assert_eq!(
        transfer_bound_chest(&items, &mut bound, &mut inv, (0, 0), 12, true),
        Ok(12)
    );
    assert_eq!(inv.get(0), Some(stack(&items, "stone", 32)));
    assert_eq!(bound.inventory().get(0), Some(stack(&items, "stone", 18)));
    // 失败操作保持两侧原样。
    assert!(transfer_bound_chest(&items, &mut bound, &mut inv, (0, 0), 99, true).is_err());
    assert_eq!(bound.inventory().get(0), Some(stack(&items, "stone", 18)));
}
