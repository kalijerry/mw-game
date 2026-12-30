use super::*;
use crate::{crafter_gives, crafter_room};
use mw_items::ItemId;

const LOG: ItemId = ItemId(0);
const HAMMER: ItemId = ItemId(2);

fn tables() -> (ItemRegistry, RecipeRegistry) {
    let items = ItemRegistry::from_json(
        r#"{"items":[{"key":"log","name":"原木","category":"block"},
            {"key":"plank","name":"木板","category":"block","max_stack":8},
            {"key":"hammer","name":"锤","category":"tool","max_stack":1,
                "durability":2,"grid_tool":true},
            {"key":"ore","name":"矿","category":"material"},
            {"key":"dust","name":"粉","category":"material"}]}"#,
    )
    .unwrap();
    let recipes = RecipeRegistry::from_json(
        &items,
        r#"{"recipes":[{"id":"plank","station":"hand","shapeless":["log"],
            "output":{"item":"plank","count":4}},
            {"id":"dust","station":"hand","shapeless":["hammer","ore"],
            "output":{"item":"dust","count":2}}]}"#,
    )
    .unwrap();
    (items, recipes)
}

fn memory(id: &str) -> Memory {
    let (items, recipes) = tables();
    Memory::of(recipes.get(id).unwrap(), &items).unwrap()
}

#[test]
fn uses_every_last_item_and_respects_the_output_limit() {
    let (items, recipes) = tables();
    let plank = memory("plank");
    let mut slots = vec![None; CRAFTER_SLOTS];
    slots[0] = Some(ItemStack::new(LOG, 3));
    let craft = |slots: &mut Vec<_>| craft(slots, Some(&plank), &items, &recipes);
    assert!(craft(&mut slots));
    assert!(craft(&mut slots));
    assert_eq!(slots[9].map(|s| s.count), Some(8));
    assert!(!craft(&mut slots), "成品格放不下");
    slots[9] = None;
    assert!(craft(&mut slots));
    assert_eq!(slots[0], None, "不用留样子");
}

#[test]
fn nothing_happens_without_a_recipe_or_with_a_stray_item() {
    let (items, recipes) = tables();
    let mut slots = vec![None; CRAFTER_SLOTS];
    slots[0] = Some(ItemStack::new(LOG, 3));
    assert!(!craft(&mut slots, None, &items, &recipes));
    slots[5] = Some(ItemStack::new(LOG, 1));
    assert!(!craft(&mut slots, Some(&memory("plank")), &items, &recipes));
}

#[test]
fn a_grid_tool_stays_in_its_cell_and_wears_out() {
    let (items, recipes) = tables();
    let dust = memory("dust");
    let mut slots = vec![None; CRAFTER_SLOTS];
    slots[0] = Some(ItemStack::new(HAMMER, 1));
    slots[1] = Some(ItemStack::new(ItemId(3), 5));
    assert!(craft(&mut slots, Some(&dust), &items, &recipes));
    assert!(craft(&mut slots, Some(&dust), &items, &recipes));
    assert_eq!(slots[0], None, "耐久用尽");
    assert_eq!(slots[1].map(|s| s.count), Some(3));
    assert!(!craft(&mut slots, Some(&dust), &items, &recipes));
}

#[test]
fn deliveries_go_only_where_the_recipe_asks_and_strays_can_be_pulled_out() {
    let (items, recipes) = tables();
    let mut slots = vec![None; CRAFTER_SLOTS];
    slots[4] = Some(ItemStack::new(LOG, 2));
    let recorded = Memory::record(&slots, &items, &recipes).unwrap();
    assert_eq!(recorded.recipe, "plank");
    let one = ItemStack::new(LOG, 1);
    let room = crafter_room(Some(&recorded), &slots, &one, &items);
    assert_eq!(room, Some((4, 2)), "照记下的摆法放");
    let other = ItemStack::new(ItemId(3), 1);
    assert_eq!(crafter_room(Some(&recorded), &slots, &other, &items), None);
    assert_eq!(crafter_room(None, &slots, &one, &items), None);
    slots[0] = Some(other);
    assert!(crafter_gives(Some(&recorded), &slots, 0, &items));
    assert!(!crafter_gives(Some(&recorded), &slots, 4, &items));
    assert!(!crafter_gives(None, &slots, 0, &items));
    assert_eq!(recorded.missing(&slots, &items), Vec::new());
}

#[test]
fn free_mode_respects_disabled_slots_and_round_trips_v5() {
    let (items, recipes) = tables();
    let mut m = Memory::empty();
    for i in 1..9 {
        assert!(m.toggle_disabled(i));
    }
    let mut slots = vec![None; CRAFTER_SLOTS];
    let log = ItemStack::new(LOG, 1);
    assert_eq!(crafter_room(Some(&m), &slots, &log, &items), Some((0, 0)));
    slots[0] = Some(log);
    assert_eq!(crafter_room(Some(&m), &slots, &log, &items), Some((0, 1)));
    assert!(!crafter_gives(Some(&m), &slots, 0, &items));
    assert!(craft(&mut slots, Some(&m), &items, &recipes));
    assert_eq!(slots[9].map(|s| s.count), Some(4));
    assert_eq!(crate::crafter_signal(&slots, Some(&m)), 8);
    let items_arc = std::sync::Arc::new(items);
    let mut c = crate::Containers::new(items_arc.clone());
    c.insert(
        [0, 0, 0],
        crate::Chest::new(CRAFTER_SLOTS, items_arc.clone()).with_memory(Some(m.clone())),
    );
    let bytes = c.encode().unwrap();
    let back = crate::Containers::decode(&bytes, items_arc).unwrap();
    assert_eq!(back.get([0, 0, 0]).unwrap().memory(), Some(&m));
}
