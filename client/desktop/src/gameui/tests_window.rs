//! 窗口内图鉴热键（`U`/`R`/`Backspace`）与按住修饰键关闭既有界面的端到端回归测试。

use super::GameUi;
use egui::{Event, Key, Modifiers, Pos2, RawInput};
use mw_items::ItemStack;
use mw_ui::{DrawCmd, DrawList, Settings, UiAction};

fn run_frame(ui: &mut GameUi, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        events,
        ..Default::default()
    };
    let _ = egui::Context::default().run_ui(input, |root| ui.run(root.ctx()));
}

fn key_ev(key: Key, shift: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ..Modifiers::NONE
        },
    }
}

#[test]
fn window_u_r_backspace_and_shift_escape_work_end_to_end_through_gameui() {
    let mut ui = GameUi::new(Settings {
        gui_scale: 1.0,
        ..Settings::default()
    })
    .unwrap();
    let iron = ui.items.id("iron_ingot").unwrap();
    let gear = ui.items.id("gear").unwrap();
    ui.player_mut().inv.set(0, Some(ItemStack::new(iron, 4)));
    ui.player_mut().inv.set(1, Some(ItemStack::new(gear, 1)));

    // 打开背包并绘制一帧，定位背包中铁锭与齿轮的屏幕位置。
    run_frame(&mut ui, vec![key_ev(Key::E, false)]);
    assert!(ui.open());
    let dock = ui.ui.dock_rect().expect("recipe dock should be visible");
    let mut list = DrawList::default();
    let data = mw_ui::Data {
        items: &ui.items,
        recipes: &ui.recipes,
    };
    ui.ui.draw_screen(&data, ui.player(), None, &mut list);
    let find_item = |target| {
        list.cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Item { rect, item, .. } if *item == target && rect.x < dock.x => {
                    Some(Pos2::new(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5))
                }
                _ => None,
            })
            .expect("item icon should be drawn in inventory")
    };
    let iron_pos = find_item(iron);
    let gear_pos = find_item(gear);

    // 悬停铁锭按 U -> 经 LookupUses 打开用途页。
    run_frame(
        &mut ui,
        vec![Event::PointerMoved(iron_pos), key_ev(Key::U, false)],
    );
    assert_eq!(
        ui.ui.dock_mut().window.target(),
        Some(&mw_ui::recipe_window::Target::Item {
            item: iron,
            uses: true
        })
    );

    // 悬停配方弹窗外并按 Backspace -> 经 LookupBack 关闭单层历史回到背包。
    run_frame(&mut ui, vec![key_ev(Key::Backspace, false)]);
    assert!(!ui.ui.dock_mut().window.is_open());

    // 悬停齿轮按 R -> 经 LookupRecipes 打开制作配方页。
    run_frame(
        &mut ui,
        vec![Event::PointerMoved(gear_pos), key_ev(Key::R, false)],
    );
    assert_eq!(
        ui.ui.dock_mut().window.target(),
        Some(&mw_ui::recipe_window::Target::Item {
            item: gear,
            uses: false
        })
    );

    // 按住 Shift 按 Esc：先关配方弹窗，再按一次关闭背包。
    run_frame(&mut ui, vec![key_ev(Key::Escape, true)]);
    assert!(!ui.ui.dock_mut().window.is_open());
    assert!(ui.open());
    ui.take_actions();
    run_frame(&mut ui, vec![key_ev(Key::Escape, true)]);
    assert!(!ui.open());
    assert_eq!(ui.take_actions(), vec![UiAction::Closed]);
}
