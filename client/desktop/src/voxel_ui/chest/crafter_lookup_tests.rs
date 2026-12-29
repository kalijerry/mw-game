//! 配方查询栏的 `+` 在自动合成器窗口打开时直接写入对应配方指令。

use crate::voxel_ui::VoxelUi;
use mw_play::{recipe_memory, Chest, ContainerOp, VoxelGame, CRAFTER_SLOTS};
use mw_ui::i18n::tr;
use mw_ui::lookup_dock::DockMode;
use mw_ui::{Button, UiEvent};

fn open_crafter() -> (VoxelGame, VoxelUi, Chest) {
    let g = crate::test_world::standing();
    let (items, _) = g.shared_catalog();
    let mut chest = Chest::new(CRAFTER_SLOTS, items);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.ui.ui.resize((1280.0, 720.0));
    vui.ui.ui.enable_recipes();
    let panel = vui.crafter_panel(&g, &chest);
    let mut adapter = super::ChestAdapter::new(&mut chest, "crafter", false);
    adapter.crafter = panel;
    let capacity = vui.ui.player().inv.len();
    vui.ui.ui.open_machine(&adapter, capacity);
    assert!(vui.ui.machine_open());
    drop(adapter);
    (g, vui, chest)
}

fn find_plus_button(
    vui: &mut VoxelUi,
    g: &VoxelGame,
    chest: &mut Chest,
    tip: &str,
) -> Option<(f32, f32)> {
    let panel = vui.crafter_panel(g, chest);
    let mut adapter = super::ChestAdapter::new(chest, "crafter", false);
    adapter.crafter = panel;
    let (items, recipes) = g.shared_catalog();
    let data = mw_ui::Data {
        items: &items,
        recipes: &recipes,
    };
    let dock = vui.ui.ui.dock_rect()?;
    let mut inv = mw_items::PlayerInv::new();
    for y in (80..540).step_by(8) {
        for x in (40..dock.x as i32).step_by(8) {
            let (fx, fy) = (x as f32, y as f32);
            vui.ui.ui.event(
                &UiEvent::Move { x: fx, y: fy },
                &data,
                &mut inv,
                Some(&mut adapter),
            );
            let mut list = mw_ui::DrawList::default();
            vui.ui
                .ui
                .draw_screen(&data, &inv, Some(&adapter), &mut list);
            if list.texts().any(|t| t == tip) {
                return Some((fx, fy));
            }
        }
    }
    None
}

#[test]
fn lookup_plus_sets_crafter_recipe_and_skips_furnace_only_items() {
    let (g, mut vui, mut chest) = open_crafter();
    let (items, recipes) = g.shared_catalog();
    let torch = items.id("torch").unwrap();
    let want_idx = recipes
        .all()
        .iter()
        .position(|r| r.output.item == torch && r.fits_grid(3))
        .unwrap() as u32;
    let tip = tr("ui.lookup.select_machine_recipe");

    vui.ui.ui.dock_mut().show(torch, DockMode::HowToMake);
    let at = find_plus_button(&mut vui, &g, &mut chest, &tip).expect("合成配方卡片应显示 +");
    {
        let panel = vui.crafter_panel(&g, &chest);
        let mut adapter = super::ChestAdapter::new(&mut chest, "crafter", false);
        adapter.crafter = panel;
        let data = mw_ui::Data {
            items: &items,
            recipes: &recipes,
        };
        let mut inv = mw_items::PlayerInv::new();
        vui.ui.ui.event(
            &UiEvent::Move { x: at.0, y: at.1 },
            &data,
            &mut inv,
            Some(&mut adapter),
        );
        vui.ui.ui.event(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &data,
            &mut inv,
            Some(&mut adapter),
        );
        let cmd = adapter.crafter.and_then(|p| p.cmd);
        assert_eq!(
            cmd,
            Some(ContainerOp {
                kind: recipe_memory::SET,
                slot: 0,
                count: want_idx + 1,
            })
        );
    }

    // 只能熔炼的物品在自动合成器里不应出现 +。
    let iron_ingot = items.id("iron_ingot").unwrap();
    let only_furnace = recipes
        .all()
        .iter()
        .filter(|r| r.output.item == iron_ingot)
        .all(|r| !r.fits_grid(3));
    if only_furnace {
        vui.ui.ui.dock_mut().show(iron_ingot, DockMode::HowToMake);
        assert_eq!(find_plus_button(&mut vui, &g, &mut chest, &tip), None);
    }
}
