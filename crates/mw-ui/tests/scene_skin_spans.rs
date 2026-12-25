//! S16 高频场景像素风界面皮肤 `SkinSpan` 回归测试：
//! 覆盖五大场景（工台/背包/饮食/创造/配方、铭刻附魔、砂床铸造、工业/库网/站点/机柜、
//! 载具驾驶舱 HUD/蓝图车队），校验预期场景槽位发射、三外观兼容且绘制严格零发声。

mod common;
mod scene_skin_fixtures;

use mw_items::PlayerInv;
use mw_ui::casting::CastingScreen;
use mw_ui::creative_screen::CreativeScreen;
use mw_ui::diet_panel::draw_diet_panel;
use mw_ui::draw::{Color, DrawList, Rect};
use mw_ui::enchant_screen::{EnchantScreen, EnchantTab, EnchantView};
use mw_ui::fleet_screen::FleetTab;
use mw_ui::inventory_screen::InventoryScreen;
use mw_ui::machine::MachineScreen;
use mw_ui::measure::FallbackMeasure;
use mw_ui::metal::{metal_bar, metal_vbar, plate};
use mw_ui::recipe_view::RecipeScreen;
use mw_ui::skin::Look;
use mw_ui::vehicle_hud::draw_vehicle_hud;
use mw_ui::widgets::{draw_flow_bar, FlowState};
use mw_ui::{
    CabinetData, CabinetScreen, Data, DietView, Settings, SiteScreen, TankRow, TankScreen, Ui,
    VaultRow, VaultScreen,
};
use scene_skin_fixtures::{
    assert_has_all, sample_casting_view, sample_enchant_view, sample_fleet_screen,
    sample_vehicle_hud, skin_keys, StubMachine,
};

#[test]
fn workbench_inventory_diet_creative_recipe_and_lookup_emit_panel_workbench() {
    let w = common::world();
    let (reg, player) = (&w.items, PlayerInv::new());
    let data = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let diet = DietView {
        enabled: true,
        bar: 16,
        max: 20,
        ..DietView::default()
    };

    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        let mut bag = InventoryScreen::new((1280.0, 720.0), 2);
        let mut b_out = DrawList::default();
        b_out.set_look(look);
        bag.draw(&data, &player, &mut b_out);
        assert_has_all(
            &skin_keys(&b_out),
            &["panel_workbench", "panel_inset", "slot"],
            "InventoryBag",
        );
        assert!(bag.take_sounds().is_empty());

        let mut bench = InventoryScreen::new((1280.0, 720.0), 3);
        let mut w_out = DrawList::default();
        w_out.set_look(look);
        bench.draw(&data, &player, &mut w_out);
        assert_has_all(
            &skin_keys(&w_out),
            &["panel_workbench", "slot"],
            "WorkbenchScreen",
        );
        assert!(bench.take_sounds().is_empty());

        let mut d_out = DrawList::default();
        d_out.set_look(look);
        draw_diet_panel(&mut d_out, Rect::new(10.0, 10.0, 220.0, 240.0), &diet);
        assert_has_all(&skin_keys(&d_out), &["panel_workbench"], "DietPanel");

        let mut creative = CreativeScreen::new((1280.0, 720.0), reg);
        let mut c_out = DrawList::default();
        c_out.set_look(look);
        creative.draw(&data, &player, &mut c_out);
        assert_has_all(&skin_keys(&c_out), &["panel_workbench"], "CreativeScreen");
        assert!(creative.take_sounds().is_empty());

        let mut recipe = RecipeScreen::new((1280.0, 720.0), reg);
        let mut r_out = DrawList::default();
        r_out.set_look(look);
        recipe.draw(&data, &player.inv, &mut r_out);
        assert_has_all(&skin_keys(&r_out), &["panel_workbench"], "RecipeScreen");
        assert!(recipe.take_sounds().is_empty());
    }

    let mut ui = Ui::new((1280.0, 720.0), Settings::default());
    ui.open_inventory(true);
    let mut ui_out = DrawList::default();
    ui.draw_screen(&data, &player, None, &mut ui_out);
    assert_has_all(&skin_keys(&ui_out), &["panel_workbench"], "Ui+LookupDock");
}

#[test]
fn enchant_and_casting_screens_emit_dedicated_skins_with_zero_audio() {
    let w = common::world();
    let (reg, player) = (&w.items, PlayerInv::new());
    let base_view = sample_enchant_view();

    for tab in EnchantTab::ALL {
        let mut s = EnchantScreen::new(
            (1280.0, 720.0),
            EnchantView {
                tab,
                ..base_view.clone()
            },
        );
        let mut out = DrawList::default();
        out.set_look(Look::Dark);
        s.draw(reg, &player, &mut out);
        assert_has_all(
            &skin_keys(&out),
            &["panel_enchant", "panel_inset", "tab_active", "tab", "slot"],
            "EnchantScreen",
        );
        assert!(s.take_sounds().is_empty());
    }

    let mut cast = CastingScreen::new((1280.0, 720.0), sample_casting_view());
    let mut c_out = DrawList::default();
    c_out.set_look(Look::Dark);
    cast.draw(&mut c_out);
    assert_has_all(
        &skin_keys(&c_out),
        &["panel_forge", "tab_active", "button_primary"],
        "CastingScreen",
    );
    assert!(cast.take_sounds().is_empty());
}

#[test]
fn console_industrial_screens_and_gauges_emit_expected_skin_spans() {
    let w = common::world();
    let (reg, player) = (&w.items, PlayerInv::new());
    let data = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let stub = StubMachine::new();
    let mut machine = MachineScreen::new((1280.0, 720.0), &stub, player.inv.len());
    let mut m_out = DrawList::default();
    machine.draw(&data, &player, &stub, &mut m_out);
    assert_has_all(
        &skin_keys(&m_out),
        &[
            "panel_console",
            "bar_bg",
            "bar_progress",
            "bar_energy_frame",
            "bar_energy",
            "bar_fluid_frame",
            "bar_fluid_fill",
            "slot",
        ],
        "MachineScreen",
    );
    assert!(machine.take_sounds().is_empty());

    let tank = TankScreen::new(
        (1280.0, 720.0),
        "储罐".into(),
        vec![TankRow {
            label: "清水".into(),
            fill: 0.5,
            marked: true,
            color: Color::rgb(0x3b8ed6),
        }],
        "4000/8000 mB".into(),
    );
    let mut t_out = DrawList::default();
    tank.draw(&mut t_out);
    assert_has_all(
        &skin_keys(&t_out),
        &["panel_console", "bar_fluid_frame", "bar_fluid_fill"],
        "TankScreen",
    );

    let vault = VaultScreen::new(
        (1280.0, 720.0),
        vec![VaultRow {
            key: 0,
            fluid: false,
            name: "铁锭".into(),
            count: 32,
            craftable: false,
        }],
        64,
    );
    let mut v_out = DrawList::default();
    vault.draw(reg, &player, &mut v_out);
    assert_has_all(&skin_keys(&v_out), &["panel_console"], "VaultScreen");

    let site = SiteScreen::new(
        (1280.0, 720.0),
        "装配站".into(),
        vec!["状态: 运转中".into()],
        vec!["切换".into()],
    );
    let mut s_out = DrawList::default();
    site.draw(&mut s_out);
    assert_has_all(
        &skin_keys(&s_out),
        &["panel_console", "button"],
        "SiteScreen",
    );

    let cab = CabinetScreen::new(
        (1280.0, 720.0),
        CabinetData {
            units: 12,
            order_slots: 4,
            power: 60,
            slots: vec![vec![None; 4]],
        },
    );
    let mut c_out = DrawList::default();
    cab.draw(reg, &mut c_out);
    assert_has_all(
        &skin_keys(&c_out),
        &["panel_console", "panel_inset", "bar_bg", "slot"],
        "CabinetScreen",
    );

    let mut g_out = DrawList::default();
    draw_flow_bar(
        &mut g_out,
        Rect::new(0.0, 0.0, 100.0, 12.0),
        0.6,
        FlowState::Running,
        0.2,
        false,
    );
    metal_bar(
        &mut g_out,
        Rect::new(0.0, 16.0, 100.0, 8.0),
        0.5,
        Color::rgb(0x4ea864),
    );
    metal_vbar(
        &mut g_out,
        Rect::new(0.0, 30.0, 12.0, 60.0),
        0.5,
        Color::rgb(0xd4a44a),
        true,
    );
    plate(&mut g_out, Rect::new(20.0, 30.0, 80.0, 20.0), "120W");
    assert_has_all(
        &skin_keys(&g_out),
        &["bar_bg", "bar_progress", "bar_energy_frame", "panel_inset"],
        "IndustrialGauges",
    );
}

#[test]
fn vehicle_hud_and_fleet_screen_emit_panel_cockpit_and_panel_hud() {
    let model = sample_vehicle_hud();
    let mut hud_out = DrawList::default();
    let rects = draw_vehicle_hud(
        &mut hud_out,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        660.0,
        &model,
        &FallbackMeasure,
    );
    assert!(!rects.is_empty());
    assert_has_all(
        &skin_keys(&hud_out),
        &["panel_cockpit", "panel_hud", "bar_bg"],
        "VehicleHud",
    );

    let mut fleet = sample_fleet_screen();
    for tab in [FleetTab::Blueprints, FleetTab::Fleet] {
        fleet.tab = tab;
        let mut f_out = DrawList::default();
        fleet.draw(&mut f_out);
        assert_has_all(
            &skin_keys(&f_out),
            &["panel_cockpit", "panel_inset", "button_primary"],
            "FleetScreen",
        );
        assert!(fleet.take_sounds().is_empty());
    }
}
