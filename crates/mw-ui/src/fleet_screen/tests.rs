//! `fleet_screen` 无头单测：6 类蓝图浏览、备料核对、创造部署、停靠跳转权限与双主题绘制。
use super::*;
use crate::draw::DrawList;
use crate::skin::Look;

fn sample_blueprints() -> Vec<BlueprintCard> {
    [
        ("car", BlueprintCategory::Land),
        ("truck", BlueprintCategory::Land),
        ("digger", BlueprintCategory::Land),
        ("boat", BlueprintCategory::Water),
        ("airship", BlueprintCategory::Air),
        ("plane", BlueprintCategory::Air),
    ]
    .into_iter()
    .map(|(id, category)| BlueprintCard {
        id: id.into(),
        name: id.into(),
        category,
        size: [7, 5, 11],
        total_blocks: 42,
        parts: vec![BlueprintPartItem {
            key: "base:planks".into(),
            label: "Wood".into(),
            need: 20,
            have: if id == "car" { 20 } else { 5 },
        }],
    })
    .collect()
}

fn sample_docks() -> Vec<DockRow> {
    vec![
        DockRow {
            number: 1,
            name: "Alpha".into(),
            pos: [0, 70, 0],
            powered: true,
        },
        DockRow {
            number: 2,
            name: "Beta".into(),
            pos: [120, 90, -40],
            powered: false,
        },
    ]
}

#[test]
fn blueprint_selection_and_creative_vs_survival_action() {
    let mut s = FleetScreen::new(
        (1280.0, 720.0),
        sample_blueprints(),
        sample_docks(),
        vec![],
        true,
    );
    assert!(s.blueprints[0].ready());
    assert!(!s.blueprints[1].ready());
    assert_eq!(s.blueprints[1].missing_kinds(), 1);

    let panel = s.panel_rect();
    let c1 = s.card_rect(panel, 1);
    let _ = s.event(&UiEvent::Move {
        x: c1.x + 10.0,
        y: c1.y + 10.0,
    });
    let _ = s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(s.selected, 1);

    let act = s.action_rect(panel);
    let _ = s.event(&UiEvent::Move {
        x: act.x + 10.0,
        y: act.y + 10.0,
    });
    let out = s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(out, vec![UiAction::Fleet(FleetCmd::Deploy("truck".into()))]);

    s.creative = false;
    let out = s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(
        out,
        vec![UiAction::Fleet(FleetCmd::CheckMaterials("truck".into()))]
    );
}

#[test]
fn dock_jump_enforces_powered_permission_in_survival() {
    let mut s = FleetScreen::new(
        (1280.0, 720.0),
        sample_blueprints(),
        sample_docks(),
        vec![],
        false,
    );
    s.set_tab(FleetTab::Fleet);
    let panel = s.panel_rect();

    // 已通电停靠点：生存允许跳转。
    let b0 = s.dock_btn_rect(panel, 0);
    let _ = s.event(&UiEvent::Move {
        x: b0.x + 4.0,
        y: b0.y + 4.0,
    });
    assert_eq!(
        s.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        }),
        vec![UiAction::Fleet(FleetCmd::VisitDock(1))]
    );

    // 未通电停靠点：生存拒绝跳转并发出 Denied 音效。
    let b1 = s.dock_btn_rect(panel, 1);
    let _ = s.event(&UiEvent::Move {
        x: b1.x + 4.0,
        y: b1.y + 4.0,
    });
    assert!(s
        .event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        })
        .is_empty());
    assert!(s.take_sounds().contains(&UiSound::Denied));

    // 创造模式下未通电也允许跳转。
    s.creative = true;
    assert_eq!(
        s.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        }),
        vec![UiAction::Fleet(FleetCmd::VisitDock(2))]
    );
}

#[test]
fn renders_both_tabs_across_all_looks() {
    let fleet = vec![FleetRow {
        id: 3,
        label: "Plane".into(),
        category: BlueprintCategory::Air,
        pos: [12, 96, -8],
        asleep: false,
        driving: true,
        docked: false,
        low_power: false,
        flood_pct: 0.0,
    }];
    let mut s = FleetScreen::new(
        (1280.0, 720.0),
        sample_blueprints(),
        sample_docks(),
        fleet,
        true,
    );
    for look in [Look::Dark, Look::Light, Look::Classic, Look::Glass] {
        s.set_tab(FleetTab::Blueprints);
        let mut out = DrawList::default();
        out.set_look(look);
        s.draw(&mut out);
        assert!(!out.cmds.is_empty());

        s.set_tab(FleetTab::Fleet);
        let mut out = DrawList::default();
        out.set_look(look);
        s.draw(&mut out);
        assert!(!out.cmds.is_empty());
    }
}
