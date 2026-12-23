//! 左侧收藏栏跨界面悬停收藏与配方卡片显式按钮测试（背包/箱子/库网、Shift+A/Ctrl+Shift+A、徽章）。

use mw_items::{BookmarkEntry, GroupMode, Inventory, ItemId, PlayerInv};
use mw_ui::bookmark_rail::{entry_badge, CraftabilityBadge};
use mw_ui::lookup_dock::DockMode;
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::recipe_window::Target;
use mw_ui::{
    Button, Data, DrawCmd, DrawList, Key, Rect, Settings, Ui, UiAction, UiEvent, UiSound, VaultRow,
};

mod common;
use common::*;

const WIDE: (f32, f32) = (1280.0, 720.0);

struct Chest {
    spec: MachineSpec,
    inv: Inventory,
}

impl MachineModel for Chest {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, _: usize) -> (u64, u64) {
        (0, 1)
    }
}

fn find_item_in(
    ui: &Ui,
    d: &Data,
    p: &PlayerInv,
    m: Option<&dyn MachineModel>,
    id: ItemId,
    bounds: Rect,
) -> Rect {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, m, &mut list);
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Item { rect, item, .. }
                if *item == id && bounds.contains(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5) =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .expect("目标区域内应能找到该物品图标")
}

fn scan_tip(ui: &mut Ui, d: &Data, p: &mut PlayerInv, area: Rect, want: &str) -> (f32, f32) {
    let mut y = area.y + 4.0;
    while y < area.bottom() {
        let mut x = area.x + 4.0;
        while x < area.right() {
            ui.event(&UiEvent::Move { x, y }, d, p, None);
            let mut list = DrawList::default();
            ui.draw_screen(d, p, None, &mut list);
            if list.texts().any(|t| t == want) {
                return (x, y);
            }
            x += 8.0;
        }
        y += 8.0;
    }
    panic!("未找到提示 {want:?}");
}

#[test]
fn hover_a_bookmarks_and_unbookmarks_across_inventory_chest_and_vault() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    let iron = w.items.id("iron_ingot").unwrap();
    let coal = w.items.id("coal").unwrap();
    let gear = w.items.id("gear").unwrap();
    p.inv.set(0, Some(stack(&w, "iron_ingot", 4)));

    // 1. 背包槽悬停按 A 收藏；再悬停左栏条目按 A 移除。
    ui.open_inventory(false);
    let lay = ui.layout_3col().unwrap();
    let inv_slot = find_item_in(&ui, &d, &p, None, iron, lay.center_rect);
    goto(&mut ui, &d, &mut p, inv_slot);
    assert_eq!(
        ui.event(&UiEvent::Key(Key::BookmarkToggle), &d, &mut p, None),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
    assert_eq!(ui.bookmarks().legacy_item_keys(), vec!["iron_ingot"]);

    let rail_item = find_item_in(&ui, &d, &p, None, iron, ui.rail_rect().unwrap());
    goto(&mut ui, &d, &mut p, rail_item);
    assert_eq!(
        ui.event(&UiEvent::Key(Key::BookmarkToggle), &d, &mut p, None),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(false)]);
    assert!(ui.bookmarks().legacy_item_keys().is_empty());

    // 2. 箱子（MachineScreen）槽悬停按 A 收藏。
    let mut chest = Chest {
        spec: MachineSpec {
            title: "箱子".into(),
            height: 39.0,
            slots: vec![SlotSpec {
                x: 0.0,
                y: 0.0,
                role: SlotRole::Input,
            }],
            gauges: Vec::new(),
        },
        inv: Inventory::new(1),
    };
    chest.inv.set(0, Some(stack(&w, "coal", 3)));
    ui.open_machine(&chest, p.inv.len());
    let lay = ui.layout_3col().unwrap();
    let chest_slot = find_item_in(&ui, &d, &p, Some(&chest), coal, lay.center_rect);
    let mv = UiEvent::Move {
        x: chest_slot.x + 4.0,
        y: chest_slot.y + 4.0,
    };
    ui.event(&mv, &d, &mut p, Some(&mut chest));
    assert_eq!(
        ui.event(
            &UiEvent::Key(Key::BookmarkToggle),
            &d,
            &mut p,
            Some(&mut chest)
        ),
        vec![UiAction::BookmarksChanged]
    );
    assert!(ui
        .bookmarks()
        .legacy_item_keys()
        .iter()
        .any(|k| k == "coal"));

    // 3. 库网终端（VaultScreen）槽悬停按 A 收藏。
    let row = VaultRow {
        key: gear.0,
        fluid: false,
        name: "齿轮".into(),
        count: 10,
        craftable: false,
    };
    ui.open_vault(vec![row], p.inv.len());
    let lay = ui.layout_3col().unwrap();
    let vault_slot = find_item_in(&ui, &d, &p, None, gear, lay.center_rect);
    goto(&mut ui, &d, &mut p, vault_slot);
    assert_eq!(
        ui.event(&UiEvent::Key(Key::BookmarkToggle), &d, &mut p, None),
        vec![UiAction::BookmarksChanged]
    );
    assert!(ui
        .bookmarks()
        .legacy_item_keys()
        .iter()
        .any(|k| k == "gear"));
}

#[test]
fn recipe_card_buttons_hotkeys_badges_and_entry_lookup() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let gear = w.items.id("gear").unwrap();
    ui.dock_mut().show(gear, DockMode::HowToMake);

    // 显式点击配方卡片头部“收藏配方”与“收藏工艺链”按钮。
    let lay = ui.layout_3col().unwrap();
    let (sx, sy) = scan_tip(&mut ui, &d, &mut p, lay.recipe_area, "收藏配方（Shift+A）");
    ui.event(&UiEvent::Move { x: sx, y: sy }, &d, &mut p, None);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
    assert!(matches!(
        ui.bookmarks().groups[0].entries[0],
        BookmarkEntry::SavedRecipe { ref output_key, .. } if output_key == "gear"
    ));

    // 三态现料可做徽章：缺料 -> 补齐铁锭后变为 Craftable。
    let saved = &ui.bookmarks().groups[0].entries[0];
    assert!(matches!(
        entry_badge(saved, &d, &p.inv, 1),
        Some(CraftabilityBadge::Missing { .. })
    ));
    p.inv.set(0, Some(stack(&w, "iron_ingot", 4)));
    assert_eq!(
        entry_badge(saved, &d, &p.inv, 1),
        Some(CraftabilityBadge::Craftable)
    );

    // 显式点击“收藏工艺链”按钮创建 ChainMode 分组。
    let (cx, cy) = scan_tip(
        &mut ui,
        &d,
        &mut p,
        lay.recipe_area,
        "收藏工艺链（Ctrl+Shift+A）",
    );
    ui.event(&UiEvent::Move { x: cx, y: cy }, &d, &mut p, None);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    let chain = ui
        .bookmarks()
        .groups
        .iter()
        .find(|g| g.mode == GroupMode::ChainMode)
        .expect("应创建工艺链分组");
    assert!(matches!(
        chain.entries.first(),
        Some(BookmarkEntry::SavedRecipe { output_key, .. }) if output_key == "gear"
    ));

    // 左键点击左栏条目直接打开对应配方，右键打开用途。
    ui.dock_mut().window.close();
    let entry_r = find_item_in(&ui, &d, &p, None, gear, ui.rail_rect().unwrap());
    goto(&mut ui, &d, &mut p, entry_r);
    press(&mut ui, &d, &mut p, Button::Left, false);
    release(&mut ui, &d, &mut p, Button::Left);
    assert!(ui.dock_mut().window.is_open());
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);

    press(&mut ui, &d, &mut p, Button::Right, false);
    assert_eq!(
        ui.dock_mut().window.target(),
        Some(&Target::Item {
            item: gear,
            uses: true
        })
    );
}
