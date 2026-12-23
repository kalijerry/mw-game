//! 机器窗口的“补盖厂房”按钮：只在非整理且有配套厂房的设备上显示，点击发出 `UiAction::CoverHall`。

use mw_items::{Inventory, PlayerInv};
use mw_ui::machine::{GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::{Button, Data, DrawList, Screen, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

struct HallMachine {
    spec: MachineSpec,
    inv: Inventory,
    hall: bool,
    sortable: bool,
}

impl MachineModel for HallMachine {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }
    fn inv(&self) -> &Inventory {
        &self.inv
    }
    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.inv
    }
    fn gauge(&self, _i: usize) -> (u64, u64) {
        (0, 1)
    }
    fn sortable(&self) -> bool {
        self.sortable
    }
    fn can_cover_hall(&self) -> bool {
        self.hall
    }
}

fn spec() -> MachineSpec {
    MachineSpec {
        title: "Pool Core".into(),
        height: 90.0,
        slots: vec![SlotSpec {
            x: 40.0,
            y: 6.0,
            role: SlotRole::Input,
        }],
        gauges: Vec::<GaugeSpec>::new(),
    }
}

fn draw(ui: &Ui, d: &Data<'_>, p: &PlayerInv, m: &HallMachine) -> DrawList {
    let mut out = DrawList::default();
    let Screen::Machine(s) = &ui.screen else {
        panic!("expected machine screen")
    };
    s.draw(d, p, m, &mut out);
    out
}

#[test]
fn cover_hall_button_only_shows_for_non_sortable_hall_devices_and_emits_action() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    let label = mw_ui::i18n::tr("ui.machine.cover_hall");

    let mut plain = HallMachine {
        spec: spec(),
        inv: Inventory::new(1),
        hall: false,
        sortable: false,
    };
    ui.open_machine(&plain, p.inv.len());
    assert!(!draw(&ui, &d, &p, &plain).texts().any(|t| t == label));

    let mut sorted = HallMachine {
        spec: spec(),
        inv: Inventory::new(1),
        hall: true,
        sortable: true,
    };
    ui.open_machine(&sorted, p.inv.len());
    assert!(!draw(&ui, &d, &p, &sorted).texts().any(|t| t == label));

    let mut m = HallMachine {
        spec: spec(),
        inv: Inventory::new(1),
        hall: true,
        sortable: false,
    };
    ui.open_machine(&m, p.inv.len());
    let list = draw(&ui, &d, &p, &m);
    let (bx, by) = list
        .cmds
        .iter()
        .find_map(|c| match c {
            mw_ui::DrawCmd::Text { x, y, text, .. } if text == &label => Some((*x, *y + 6.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {label}: {:?}", list.texts().collect::<Vec<_>>()));

    ui.event(&UiEvent::Move { x: bx, y: by }, &d, &mut p, Some(&mut m));
    let actions = ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        Some(&mut m),
    );
    assert_eq!(actions, [UiAction::CoverHall]);
    // Avoid unused mut warnings in case signature changes.
    let _ = &mut plain;
    let _ = &mut sorted;
}
