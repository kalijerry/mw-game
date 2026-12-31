//! 自动合成器界面空槽右键切换禁用开关与自由模式槽位过滤测试。

use super::crafter;
use mw_items::ItemStack;
use mw_play::{recipe_memory, Chest, ContainerOp, CrafterMemory, VoxelGame, CRAFTER_SLOTS};
use mw_ui::i18n::tr;
use mw_ui::machine::{MachineModel, MachineScreen};
use mw_ui::slots::Region;
use mw_ui::{Button, UiEvent};
use std::rc::Rc;

fn slot_center(screen: &MachineScreen, index: usize) -> (f32, f32) {
    let (rect, _) = screen
        .panel
        .slots
        .iter()
        .find(|&&(_, t)| t.region == Region::Machine && t.index == index)
        .unwrap();
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

fn right_click_slot(
    g: &VoxelGame,
    chest: &mut Chest,
    memory: Option<CrafterMemory>,
    options: &Rc<Vec<mw_ui::machine_recipe::RecipeOption>>,
    slot: usize,
) -> Option<ContainerOp> {
    let (items, recipes) = g.shared_catalog();
    let mut adapter = super::ChestAdapter::new(chest, "crafter", false);
    adapter.crafter = Some(crafter::Panel::new(g, memory, options.clone(), None));
    let mut player = mw_items::PlayerInv::new();
    let mut screen = MachineScreen::new((1280.0, 720.0), &adapter, player.inv.len());
    let (x, y) = slot_center(&screen, slot);
    let data = mw_ui::Data {
        items: &items,
        recipes: &recipes,
    };
    screen.event(&UiEvent::Move { x, y }, &data, &mut player, &mut adapter);
    screen.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &data,
        &mut player,
        &mut adapter,
    );
    adapter.crafter.and_then(|p| p.cmd)
}

#[test]
fn right_click_empty_crafter_slot_emits_toggle_slot_and_guards_invalid_cells() {
    let g = crate::test_world::standing();
    let (items, recipes) = g.shared_catalog();
    let options = Rc::new(crafter::options(&g));
    let mut chest = Chest::new(CRAFTER_SLOTS, items.clone());
    let stone = items.id("stone").unwrap();

    // 空手右键空合成格 4 -> 发出 TOGGLE_SLOT(slot=4, count=0)。
    assert_eq!(
        right_click_slot(&g, &mut chest, None, &options, 4),
        Some(ContainerOp {
            kind: recipe_memory::TOGGLE_SLOT,
            slot: 4,
            count: 0,
        })
    );

    // 成品格（9）拒绝切换。
    assert_eq!(right_click_slot(&g, &mut chest, None, &options, 9), None);

    // 非空槽位拒绝切换。
    chest.set_slot(4, Some(ItemStack::new(stone, 1)));
    assert_eq!(right_click_slot(&g, &mut chest, None, &options, 4), None);

    // 固定配方必用槽拒绝切换，无关空槽允许切换。
    chest.set_slot(4, None);
    let torch = items.id("torch").unwrap();
    let recipe = recipes
        .all()
        .iter()
        .find(|r| r.output.item == torch && r.fits_grid(3))
        .unwrap();
    let memory = CrafterMemory::of(recipe, &items).unwrap();
    let req_slot = memory.cells.iter().position(Option::is_some).unwrap();
    let free_slot = memory.cells.iter().position(Option::is_none).unwrap();

    assert_eq!(
        right_click_slot(&g, &mut chest, Some(memory.clone()), &options, req_slot),
        None
    );
    assert_eq!(
        right_click_slot(&g, &mut chest, Some(memory), &options, free_slot),
        Some(ContainerOp {
            kind: recipe_memory::TOGGLE_SLOT,
            slot: free_slot as u16,
            count: 0,
        })
    );
}

#[test]
fn free_mode_disabled_slot_blocks_input_and_allows_enabled_slots_for_quick_move() {
    let g = crate::test_world::standing();
    let (items, _) = g.shared_catalog();
    let options = Rc::new(crafter::options(&g));
    let mut mem = CrafterMemory::empty();
    mem.toggle_disabled(0);
    let mut chest = Chest::new(CRAFTER_SLOTS, items.clone());
    let stone = items.id("stone").unwrap();

    let mut adapter = super::ChestAdapter::new(&mut chest, "crafter", false);
    adapter.crafter = Some(crafter::Panel::new(&g, Some(mem), options, None));

    assert!(adapter.slot_disabled(0));
    assert!(!adapter.slot_disabled(1));
    assert!(!adapter.accepts(0, stone));
    assert!(adapter.accepts(1, stone));
    assert!(!adapter.quick_accepts(0, stone));
    assert!(adapter.quick_accepts(1, stone));
    assert_eq!(
        adapter.status(),
        Some(tr("ui.crafter.disabled_slots").replace("{}", "1"))
    );
}
