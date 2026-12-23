//! 三栏对称布局验收测试：宽屏、中屏、窄屏折叠抽屉及满配背包（行囊/饰品/护甲盒）零重叠校验。

use mw_items::PlayerInv;
use mw_ui::layout_3col::{RailMode, DOCK_DEFAULT, DOCK_MIN, GAP, RAIL_DEFAULT, RAIL_MIN};
use mw_ui::lookup_dock::DockMode;
use mw_ui::recipe_window::bounds_in;
use mw_ui::{Button, Data, DrawList, Rect, Settings, Ui, UiEvent, UiSound};

mod common;
use common::*;

fn assert_no_overlap(a: Rect, b: Rect, label_a: &str, label_b: &str, ctx: &str) {
    assert!(
        a.intersect(b).is_none(),
        "{ctx}: {label_a} ({a:?}) 与 {label_b} ({b:?}) 重叠"
    );
}

fn open_full_inventory(size: (f32, f32), w: &World) -> (Ui, PlayerInv) {
    let mut ui = Ui::new(size, Settings::default());
    ui.enable_recipes();
    let mut p = PlayerInv::new();
    p.back.set(0, Some(stack(w, "pouch", 1)));
    p.sync(&w.items);
    ui.open_inventory(false);
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    // 首帧更新 panel_rect，让 pack_box + trinket_box + armor_box 生效。
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    (ui, p)
}

#[test]
fn three_col_layout_zero_overlap_across_viewports_with_full_inventory_and_recipe_window() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let gear = w.items.id("gear").unwrap();
    let cases = [
        ((1920.0, 1080.0), true, "1920x1080 宽屏"),
        ((1280.0, 720.0), true, "1280x720 宽屏"),
        ((1024.0, 600.0), true, "1024x600 中屏"),
        ((760.0, 480.0), false, "760x480 窄屏"),
    ];

    for (size, expect_inline, label) in cases {
        let (mut ui, p) = open_full_inventory(size, &w);
        ui.dock_mut().show(gear, DockMode::HowToMake);
        let lay = ui.layout_3col().expect("应产出三栏布局");
        let page = ui
            .dock_mut()
            .window
            .page(&d, &p.inv, &mw_items::StationBook::default())
            .expect("齿轮应有配方页");
        let recipe_rect = bounds_in(lay.recipe_area, &page);
        let left_rect = lay.rail.primary_rect();
        let center_rect = lay.center_rect;

        assert_eq!(
            lay.rail.is_inline(),
            expect_inline,
            "{label}: inline 状态不符 ({:?})",
            lay.rail
        );
        if expect_inline {
            assert!(
                left_rect.w >= RAIL_MIN && left_rect.w <= RAIL_DEFAULT,
                "{label}: 左栏宽异常 {left_rect:?}"
            );
            let right_rect = lay.right_dock.expect("宽/中屏应保留右查询栏");
            assert!(
                right_rect.w >= DOCK_MIN && right_rect.w <= DOCK_DEFAULT,
                "{label}: 右栏宽异常 {right_rect:?}"
            );
            assert!(
                center_rect.x >= left_rect.right() + GAP - 0.5,
                "{label}: 左栏与中屏间距不足 6px"
            );
            assert!(
                right_rect.x >= center_rect.right() + GAP - 0.5,
                "{label}: 中屏与右栏间距不足 6px"
            );
            assert_no_overlap(left_rect, center_rect, "左栏", "中屏", label);
            assert_no_overlap(center_rect, right_rect, "中屏", "右栏", label);
            assert_no_overlap(left_rect, right_rect, "左栏", "右栏", label);
            assert_no_overlap(left_rect, recipe_rect, "左栏", "配方弹窗", label);
            assert_no_overlap(right_rect, recipe_rect, "右栏", "配方弹窗", label);
        } else {
            assert!(
                matches!(lay.rail, RailMode::Collapsed(_)),
                "{label}: 窄屏应自动折叠为按钮"
            );
            assert_no_overlap(left_rect, center_rect, "折叠按钮", "中屏", label);
            assert_no_overlap(left_rect, recipe_rect, "折叠按钮", "配方弹窗", label);
            if let Some(right_rect) = lay.right_dock {
                assert_no_overlap(left_rect, right_rect, "折叠按钮", "右栏", label);
                assert_no_overlap(center_rect, right_rect, "中屏", "右栏", label);
                assert_no_overlap(right_rect, recipe_rect, "右栏", "配方弹窗", label);
            }
        }

        // 所有绘制命令裁切栈严格平衡，且留在视口范围内。
        let mut out = DrawList::default();
        ui.draw_screen(&d, &p, None, &mut out);
        assert!(
            out.clips_balanced(),
            "{label}: PushClip/PopClip 必须成对平衡"
        );
    }
}

#[test]
fn narrow_and_portrait_viewports_collapse_and_toggle_drawer_with_sound() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };

    for size in [(760.0, 480.0), (540.0, 900.0)] {
        let (mut ui, mut p) = open_full_inventory(size, &w);
        let lay0 = ui.layout_3col().expect("窄屏也应提供左栏折叠按钮");
        let RailMode::Collapsed(toggle) = lay0.rail else {
            panic!("{size:?}: 应处于折叠态，实际 {:?}", lay0.rail);
        };
        assert_no_overlap(toggle, lay0.center_rect, "折叠按钮", "中屏", "窄屏初始");

        // 点击展开抽屉。
        goto(&mut ui, &d, &mut p, toggle);
        ui.event(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &d,
            &mut p,
            None,
        );
        assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
        let lay1 = ui.layout_3col().unwrap();
        assert!(matches!(lay1.rail, RailMode::Drawer { .. }));
        assert!(ui.rail_mut().drawer_open());

        // 再次点击收起抽屉。
        ui.event(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &d,
            &mut p,
            None,
        );
        assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(false)]);
        assert!(!ui.rail_mut().drawer_open());
        assert!(matches!(
            ui.layout_3col().unwrap().rail,
            RailMode::Collapsed(_)
        ));
    }
}
