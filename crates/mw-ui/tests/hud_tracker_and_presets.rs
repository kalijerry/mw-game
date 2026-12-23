//! 配方图鉴 S08 验收测试（上）：HUD 备料追踪与方案导入导出/未知键告警。

use mw_items::{GroupMode, PlayerInv};
use mw_ui::hud_tracker::{collect_tracked, HudTrackerConfig};
use mw_ui::{Button, Data, DrawList, Key, Rect, Settings, Ui, UiAction, UiEvent};

mod common;
use common::*;

const WIDE: (f32, f32) = (1280.0, 720.0);

#[test]
fn hud_tracker_live_progress_pack_stock_and_multi_res_zero_overlap() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    let gear_rid = mw_items::lookup::how_to_make(&w.recipes, w.items.id("gear").unwrap(), &p.inv)
        [0]
    .0
    .id
    .clone();
    ui.update_bookmarks(|b| {
        let gid = b.create_group("齿轮备料", GroupMode::ChainMode);
        b.add_saved_recipe(Some(&gid), &gear_rid, "gear", 1, Default::default());
        b.group_mut(&gid).unwrap().pinned_hud = true;
        true
    });

    // 1. 初始缺料 -> 往背包与行囊分批放入原料，进度实时推进直至凑齐并标记 ✓ + 备料完成。
    let before = collect_tracked(&d, &p, ui.bookmarks(), ui.hud_tracker_config());
    assert_eq!(before.len(), 1);
    assert!(!before[0].all_ready && !before[0].rows.is_empty());

    p.back.set(0, Some(stack(&w, "pouch", 1)));
    p.sync(&w.items);
    for (i, row) in before[0].rows.iter().enumerate() {
        let half = (row.need / 2).max(1) as u32;
        p.inv.set(i, Some(stack(&w, &row.item_key, half)));
        if row.need > u64::from(half) {
            p.pack.set(
                i,
                Some(stack(
                    &w,
                    &row.item_key,
                    (row.need - u64::from(half)) as u32,
                )),
            );
        }
    }
    let after = collect_tracked(&d, &p, ui.bookmarks(), ui.hud_tracker_config());
    assert!(
        after[0].all_ready,
        "背包+行囊凑齐后应为 all_ready: {after:?}"
    );
    let mut hud_list = DrawList::default();
    let rect = ui
        .draw_hud(&d, &p, WIDE, true, &mut hud_list)
        .expect("应渲染 HUD 备料追踪");
    assert!(hud_list.texts().any(|t| t.contains('✓')));
    assert!(hud_list.texts().any(|t| t.contains("备料完成")));
    assert!(rect.w > 100.0 && rect.h > 40.0);

    // 2. 隐藏已齐原料与最大行数配置。
    let cfg = HudTrackerConfig {
        hide_completed: true,
        max_rows: 1,
        ..Default::default()
    };
    let hidden = collect_tracked(&d, &p, ui.bookmarks(), &cfg);
    assert!(hidden[0].rows.is_empty() && hidden[0].all_ready);

    // 3. 多分辨率下与小地图、聊天框、目标卡、快捷栏零重叠。
    for size in [
        (1920.0, 1080.0),
        (1280.0, 720.0),
        (800.0, 600.0),
        (640.0, 480.0),
    ] {
        let minimap = Rect::new(size.0 - 140.0, 8.0, 132.0, 132.0);
        let goal = Rect::new(8.0, 8.0, 180.0, 64.0);
        let chat = Rect::new(8.0, size.1 - 150.0, 220.0, 110.0);
        let hotbar = mw_ui::hud::hotbar_bounds_rect(size, true);
        ui.set_hud_avoid(vec![minimap, goal, chat]);
        let placed = ui
            .draw_hud(&d, &p, size, true, &mut DrawList::default())
            .unwrap_or_else(|| panic!("{size:?} 下应找到无重叠边角位"));
        for (name, r) in [
            ("minimap", minimap),
            ("goal", goal),
            ("chat", chat),
            ("hotbar", hotbar),
        ] {
            assert!(
                placed.intersect(r).is_none(),
                "{size:?}: {placed:?} 与 {name} ({r:?}) 重叠"
            );
        }
    }
}

#[test]
fn preset_export_import_roundtrip_unknown_keys_warning_and_errors() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let gear_rid = mw_items::lookup::how_to_make(&w.recipes, w.items.id("gear").unwrap(), &p.inv)
        [0]
    .0
    .id
    .clone();
    let gid = ui.bookmarks().groups.len();
    ui.update_bookmarks(|b| {
        let id = b.create_group("建厂组合", GroupMode::ChainMode);
        b.scale_group_count(&id, 3);
        b.add_saved_recipe(Some(&id), &gear_rid, "gear", 2, Default::default());
        b.toggle_item(Some(&id), "coal");
        true
    });
    let orig = ui.bookmarks().groups[gid].clone();

    // 导出并点击复制 -> 发出 UiAction::CopyClipboard(json)。
    let snap = ui.bookmarks().clone();
    assert!(ui.rail_mut().open_export(&snap, &orig.id));
    assert!(ui.preset_dialog_open());
    let copy_btn = ui
        .rail_mut()
        .preset_dialog()
        .unwrap()
        .button_rects(WIDE, false)[0];
    assert!(copy_btn.w >= 36.0 && copy_btn.h >= 36.0);
    goto(&mut ui, &d, &mut p, copy_btn);
    let actions = press(&mut ui, &d, &mut p, Button::Left, false);
    let json = match actions.as_slice() {
        [UiAction::CopyClipboard(s)] => s.clone(),
        other => panic!("预期 CopyClipboard，实际 {other:?}"),
    };
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert!(!ui.preset_dialog_open());

    // 打开导入 -> 点击粘贴触发 RequestPaste -> 回传 UiEvent::Paste -> 确认导入 100% 还原。
    ui.rail_mut().open_import();
    let btns = ui
        .rail_mut()
        .preset_dialog()
        .unwrap()
        .button_rects(WIDE, false);
    goto(&mut ui, &d, &mut p, btns[0]);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::RequestPaste]
    );
    ui.event(&UiEvent::Paste(json.clone()), &d, &mut p, None);
    goto(&mut ui, &d, &mut p, btns[1]);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    let imported = ui.bookmarks().groups.last().unwrap();
    assert_eq!(
        (
            &imported.name,
            imported.mode,
            imported.batch_multiplier,
            &imported.entries
        ),
        (&orig.name, orig.mode, orig.batch_multiplier, &orig.entries)
    );

    // 未知 item_key 告警且不崩溃，损坏 JSON 给清晰报错。
    ui.rail_mut().open_import();
    let with_unknown = json.replace("\"coal\"", "\"mod_missing:mystery_core\"");
    ui.event(&UiEvent::Paste(with_unknown), &d, &mut p, None);
    let rep = ui
        .rail_mut()
        .preset_dialog()
        .unwrap()
        .import_preview()
        .unwrap()
        .as_ref()
        .unwrap();
    assert_eq!(rep.unknown_items, vec!["mod_missing:mystery_core"]);
    let mut out = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut out);
    assert!(out.texts().any(|t| t.contains("mod_missing:mystery_core")));

    ui.event(&UiEvent::Paste("{bad json".into()), &d, &mut p, None);
    assert!(ui
        .rail_mut()
        .preset_dialog()
        .unwrap()
        .import_preview()
        .unwrap()
        .is_err());
    let mut err_out = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut err_out);
    assert!(err_out.texts().any(|t| t.contains("JSON")));
}
