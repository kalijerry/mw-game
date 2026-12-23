//! S07 综合验收测试：动态人物框、饮食营养平衡面板、外置创造页签、8 扇区径向轮盘与富文本提示卡。

use mw_items::enchant::{EnchantData, EnchantEntry};
use mw_items::{ItemStack, PlayerInv};
use mw_ui::{
    tips, Button, Data, DietBuffsView, DietView, DrawCmd, DrawList, Screen, Settings, Ui, UiEvent,
};

mod common;
use common::*;

#[test]
fn dynamic_figure_changes_when_equipping_armor_and_diet_panel_toggles_in_survival() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut ui = Ui::new((1280.0, 720.0), Settings::default());
    ui.set_diet(Some(DietView {
        enabled: true,
        bar: 18,
        max: 20,
        saturation_milli: 4500,
        nutrients: [80, 65, 20, 90],
        variety: 8,
        buffs: DietBuffsView {
            move_speed: 6,
            regen: 12,
            melee: 5,
            fall_damage: -10,
            mine: 8,
        },
    }));
    let mut p = PlayerInv::new();
    ui.open_inventory(false);

    let mut bare = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut bare);

    if let Some(helm) = w.items.id("iron_helmet") {
        p.armor.set(0, Some(ItemStack::new(helm, 1)));
    }
    if let Some(chest) = w.items.id("iron_chestplate") {
        p.armor.set(1, Some(ItemStack::new(chest, 1)));
    }
    let mut armored = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut armored);
    assert_ne!(
        bare.cmds, armored.cmds,
        "穿戴护甲后人物框与护甲读数应实时变化"
    );

    // 点击「饮食营养」按钮展开面板并核对 4 项营养、多样性与 5 项增益读数。
    let toggle = {
        let Screen::Inventory(inv) = &ui.screen else {
            panic!("应为背包页")
        };
        inv.diet_toggle_rect(&w.items, &p)
            .expect("生存背包应有饮食营养切换按钮")
    };
    goto(&mut ui, &d, &mut p, toggle);
    press(&mut ui, &d, &mut p, Button::Left, false);

    let mut with_diet = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut with_diet);
    assert!(with_diet.clips_balanced());
    let texts: Vec<&str> = with_diet.texts().collect();
    assert!(texts.iter().any(|t| t.contains("80%")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("20%")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("8/12")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("+12%")), "{texts:?}");
}

#[test]
fn radial_wheel_emits_sectors_arcs_and_directional_needle() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    ui.event(
        &UiEvent::Move {
            x: SIZE.0 * 0.5 + 80.0,
            y: SIZE.1 * 0.5,
        },
        &d,
        &mut PlayerInv::new(),
        None,
    );
    let mut out = DrawList::default();
    ui.draw_screen(&d, &PlayerInv::new(), None, &mut out);
    let sectors = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Sector { .. }))
        .count();
    let arcs = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Arc { .. }))
        .count();
    let needles = out
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Polyline { .. }))
        .count();
    assert!(sectors >= 9, "应渲染 8 扇区 + 中心死区圆盘，实际 {sectors}");
    assert!(arcs >= 9, "应渲染扇区外弧与中心环，实际 {arcs}");
    assert!(needles >= 1, "悬停扇区时应绘制方向指示针");
}

#[test]
fn rich_item_tooltip_renders_enchants_synergy_and_curse_warning() {
    let w = world();
    let pick = w.items.id("iron_pick").unwrap();
    let data = EnchantData {
        entries: vec![
            EnchantEntry::new("auto_smelt", 1),
            EnchantEntry::new("curse_greed", 1),
            EnchantEntry::new("magnet_pull", 1),
        ],
        ..EnchantData::default()
    };
    let enchanted = w
        .items
        .with_enchant(ItemStack::new(pick, 1), Some(&data))
        .unwrap();
    let mut out = DrawList::default();
    tips::draw_item_tooltip(&mut out, &w.items, enchanted, 120.0, 120.0, (1280.0, 720.0));
    let texts: Vec<&str> = out.texts().collect();
    assert!(
        texts.iter().any(|t| t.contains("熔核直收")),
        "提示卡应展示词条共鸣标签: {texts:?}"
    );
    assert!(
        out.cmds.iter().any(|c| matches!(
            c,
            DrawCmd::Icon {
                kind: mw_ui::IconKind::Warn,
                ..
            }
        )),
        "双刃禁忌刻痕应渲染告警图标"
    );
}
