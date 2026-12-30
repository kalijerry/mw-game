//! 机器窗口的 T1 储液格设置页，显示权威回报的实存、预留与指定。

use super::{MachineCmd, RemoteMachine, KIND_CONFIGURE};
use mw_play::{compartment_setting, fluid_label, CompartmentTankSettings};
use mw_ui::i18n::{tr, tr_args};

pub(super) fn draw(
    ctx: &egui::Context,
    machine: &RemoteMachine,
    settings: &CompartmentTankSettings,
    open: &mut bool,
) -> Option<MachineCmd> {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        return None;
    }
    let can_edit = machine.win.process.as_ref().is_some_and(|p| p.formed);
    let auto = tr("play.compartment_tank.automatic");
    let empty = tr("ui.machine.tank_empty");
    let mut choice = None;
    egui::Window::new(tr("play.compartment_tank.settings"))
        .id(egui::Id::new("compartment_tank_settings"))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .open(open)
        .show(ctx, |ui| {
            if !can_edit {
                ui.label(tr("play.compartment_tank.broken"));
            }
            for (index, ((designated, reserved), tank)) in
                settings.cells.iter().zip(&machine.win.tanks).enumerate()
            {
                let fluid = if tank.fluid.is_empty() {
                    empty.clone()
                } else {
                    fluid_label(&tank.fluid)
                };
                ui.label(tr_args(
                    "play.compartment_tank.cell_balance",
                    &[
                        ("cell", &(index + 1).to_string()),
                        ("fluid", &fluid),
                        ("held", &tank.amount.to_string()),
                        ("reserved", &reserved.to_string()),
                    ],
                ));
                let occupied = tank.amount > 0 || *reserved > 0;
                if occupied {
                    ui.label(tr_args(
                        "play.compartment_tank.cell_occupied",
                        &[("cell", &(index + 1).to_string())],
                    ));
                }
                let selected = if designated.is_empty() {
                    auto.clone()
                } else {
                    fluid_label(designated)
                };
                ui.add_enabled_ui(can_edit, |ui| {
                    egui::ComboBox::from_id_salt(index)
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(designated.is_empty(), auto.as_str())
                                .clicked()
                                && !designated.is_empty()
                            {
                                choice = Some((index, None));
                            }
                            for fluid in &settings.fluids {
                                let selected = designated == fluid;
                                let compatible = !occupied || *fluid == tank.fluid;
                                let pick = ui.add_enabled_ui(compatible, |ui| {
                                    ui.selectable_label(selected, fluid_label(fluid))
                                });
                                if pick.inner.clicked() && !selected {
                                    choice = Some((index, Some(fluid.as_str())));
                                }
                            }
                        });
                });
            }
        });
    let (index, fluid) = choice?;
    let pos = machine.pos;
    Some(MachineCmd {
        pos: [pos.x, pos.y, pos.z],
        kind: KIND_CONFIGURE,
        item: compartment_setting(index as u8, fluid),
        count: 1,
    })
}
