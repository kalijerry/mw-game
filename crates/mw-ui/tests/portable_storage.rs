//! 收纳袋悬停容量条/缩略图/滚轮切换/右键取出与便携箱悬停摘要测试。

use mw_items::{
    Cursor, Inventory, ItemRegistry, ItemStack, PortableBoxPayload, PORTABLE_BOX_SLOTS,
};
use mw_ui::draw::{DrawCmd, DrawList, Rect};
use mw_ui::input::{Button, UiEvent};
use mw_ui::slots::{Containers, Region, SlotEvent, SlotPanel, Target};
use mw_ui::tips::{draw_item_tooltip, stack_lines};

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"bundle","name":"收纳袋","category":"other","max_stack":1,"color":11042138},
            {"key":"portable_box_red","name":"红色便携折叠储物箱","category":"block","max_stack":1,"color":12073526},
            {"key":"stone","name":"石头","category":"block","max_stack":64,"color":8421504},
            {"key":"pearl","name":"晶球","category":"other","max_stack":16,"color":4638952}
        ]}"#,
    )
    .unwrap()
}

struct BagCtx {
    inv: Inventory,
    cur: Cursor,
}

impl Containers for BagCtx {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        (region == Region::Player).then_some((&mut self.inv, &mut self.cur))
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.cur
    }

    fn quick_move(&mut self, _reg: &ItemRegistry, _t: Target) {}
    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}

#[test]
fn bundle_scroll_selects_and_right_click_extracts_exact_stack() {
    let r = reg();
    let stone = ItemStack::new(r.id("stone").unwrap(), 10);
    let pearl = ItemStack::new(r.id("pearl").unwrap(), 4);
    let bag = ItemStack::new(r.id("bundle").unwrap(), 1);
    let (bag, _) = r.bundle_insert(bag, stone).unwrap();
    let (bag, _) = r.bundle_insert(bag, pearl).unwrap();

    let mut ctx = BagCtx {
        inv: Inventory::new(1),
        cur: Cursor::default(),
    };
    ctx.inv.set(0, Some(bag));
    let mut panel = SlotPanel::new(vec![(
        Rect::new(0.0, 0.0, 36.0, 36.0),
        Target {
            region: Region::Player,
            index: 0,
        },
    )]);
    panel.pointer = (10.0, 10.0);

    // 默认选中后加入的 pearl；滚轮 +1 循环回到 stone。
    let ev = panel.event(&UiEvent::Scroll(1), &r, &mut ctx);
    assert_eq!(ev, vec![SlotEvent::Changed]);
    assert_eq!(
        r.bundle_summary(ctx.inv.get(0).unwrap()).unwrap().selected,
        0
    );

    // 右键精准取出选中项 stone×10，剩余 pearl×4 仍在袋内。
    panel.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &r,
        &mut ctx,
    );
    panel.event(
        &UiEvent::Release {
            button: Button::Right,
        },
        &r,
        &mut ctx,
    );
    assert_eq!(ctx.cur.0, Some(stone));
    assert_eq!(
        r.bundle_summary(ctx.inv.get(0).unwrap())
            .unwrap()
            .used_weight,
        16
    );

    // 再持 stone 右键装回收纳袋，总权重恢复 26 且光标清空。
    panel.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &r,
        &mut ctx,
    );
    panel.event(
        &UiEvent::Release {
            button: Button::Right,
        },
        &r,
        &mut ctx,
    );
    assert_eq!(ctx.cur.0, None);
    assert_eq!(
        r.bundle_summary(ctx.inv.get(0).unwrap())
            .unwrap()
            .used_weight,
        26
    );

    // 异常堆叠态收纳袋（count > 1）滚轮不改写，右键走常规拆分而非取出。
    let stacked = ctx.inv.get(0).unwrap().with_count(2);
    ctx.inv.set(0, Some(stacked));
    assert!(panel.event(&UiEvent::Scroll(1), &r, &mut ctx).is_empty());
    assert_eq!(ctx.inv.get(0).unwrap().count, 2);
    panel.event(
        &UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
        &r,
        &mut ctx,
    );
    panel.event(
        &UiEvent::Release {
            button: Button::Right,
        },
        &r,
        &mut ctx,
    );
    assert_eq!(ctx.cur.0.unwrap().count, 1);
    assert_eq!(ctx.inv.get(0).unwrap().count, 1);
}

#[test]
fn tooltips_render_bundle_thumbnails_and_portable_box_preview() {
    let r = reg();
    let stone = ItemStack::new(r.id("stone").unwrap(), 12);
    let pearl = ItemStack::new(r.id("pearl").unwrap(), 2);
    let bag = ItemStack::new(r.id("bundle").unwrap(), 1);
    let (bag, _) = r.bundle_insert(bag, stone).unwrap();
    let (bag, _) = r.bundle_insert(bag, pearl).unwrap();

    let lines = stack_lines(&r, bag);
    assert!(lines.iter().any(|l| l.contains("20/64")), "{lines:?}");

    let mut out = DrawList::default();
    draw_item_tooltip(&mut out, &r, bag, 10.0, 10.0, (800.0, 600.0));
    let thumbs = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Item { .. }))
        .count();
    assert_eq!(thumbs, 2, "收纳袋悬停预览应绘制全部内容缩略图");

    let mut slots = vec![None; PORTABLE_BOX_SLOTS];
    slots[0] = Some(stone);
    slots[5] = Some(pearl);
    let payload = PortableBoxPayload::from_slots(&r, &slots).unwrap().unwrap();
    let pbox = r
        .with_portable_box_contents(
            ItemStack::new(r.id("portable_box_red").unwrap(), 1),
            Some(&payload),
        )
        .unwrap();
    let pbox_lines = stack_lines(&r, pbox);
    assert!(
        pbox_lines.iter().any(|l| l.contains("2/27")),
        "{pbox_lines:?}"
    );
    let stone_label = mw_ui::i18n::item_def_name(r.get(r.id("stone").unwrap()));
    assert!(
        pbox_lines
            .iter()
            .any(|l| l.contains(&format!("{stone_label} ×12"))),
        "{pbox_lines:?}"
    );

    let mut pbox_draw = DrawList::default();
    draw_item_tooltip(&mut pbox_draw, &r, pbox, 10.0, 10.0, (800.0, 600.0));
    assert!(!pbox_draw.cmds.is_empty());
}
