//! 载具蓝图工坊与车队/停靠管理面板宿主接线。
use super::super::Play;
use mw_play::{vehicle_blueprints, BlueprintKind, Craft};
use mw_ui::fleet_screen::{
    BlueprintCard, BlueprintCategory, BlueprintPartItem, DockRow, FleetCmd, FleetRow,
};
use mw_ui::i18n::{tr, tr_args};
use mw_world::{coord, BlockPos};

const AHEAD: i32 = 20;
const LIFT: i32 = 16;

fn kind_to_category(kind: BlueprintKind) -> BlueprintCategory {
    match kind {
        BlueprintKind::Land => BlueprintCategory::Land,
        BlueprintKind::Water => BlueprintCategory::Water,
        BlueprintKind::Air => BlueprintCategory::Air,
    }
}

fn craft_to_category(craft: Craft) -> BlueprintCategory {
    match craft {
        Craft::Car => BlueprintCategory::Land,
        Craft::Boat => BlueprintCategory::Water,
        Craft::Lifter | Craft::Plane => BlueprintCategory::Air,
    }
}

fn part_label(key: &str, items: &mw_items::ItemRegistry) -> String {
    let short = key.split(':').nth(1).unwrap_or(key);
    items
        .id(short)
        .map_or_else(|| short.to_owned(), |id| items.get(id).name.clone())
}

impl Play {
    /// 打开双页签蓝图工坊与车队/停靠管理面板。
    pub(in crate::voxel_app) fn open_fleet_panel(&mut self) {
        let items = self.vui.ui.items();
        let inv = &self.vui.ui.player().inv;
        let blueprints: Vec<BlueprintCard> = vehicle_blueprints()
            .into_iter()
            .map(|bp| {
                let parts = bp
                    .parts
                    .into_iter()
                    .map(|p| {
                        let short = p.key.split(':').nth(1).unwrap_or(&p.key);
                        let have = items.id(short).map_or(0, |id| inv.count(id));
                        BlueprintPartItem {
                            label: part_label(&p.key, items),
                            key: p.key,
                            need: p.count,
                            have,
                        }
                    })
                    .collect();
                BlueprintCard {
                    id: bp.id.to_owned(),
                    name: tr(&format!("ui.fleet.bp_{}", bp.id)),
                    category: kind_to_category(bp.kind),
                    size: bp.size,
                    total_blocks: bp.total_blocks,
                    parts,
                }
            })
            .collect();
        let docks: Vec<DockRow> = self
            .game
            .docks()
            .into_iter()
            .map(|d| DockRow {
                number: d.number,
                name: tr(d.name_key),
                pos: [
                    d.feet.x.floor() as i64,
                    d.feet.y.floor() as i64,
                    d.feet.z.floor() as i64,
                ],
                powered: d.powered,
            })
            .collect();
        let fleet: Vec<FleetRow> = self
            .game
            .fleet_overview()
            .into_iter()
            .map(|f| FleetRow {
                id: f.id,
                label: tr(match f.craft {
                    Craft::Car => "desk.flow.craft_car",
                    Craft::Boat => "desk.flow.craft_boat",
                    Craft::Lifter => "desk.flow.craft_lifter",
                    Craft::Plane => "desk.flow.craft_plane",
                }),
                category: craft_to_category(f.craft),
                pos: [
                    f.pos[0].floor() as i64,
                    f.pos[1].floor() as i64,
                    f.pos[2].floor() as i64,
                ],
                asleep: f.asleep,
                driving: f.driving,
                docked: f.docked,
                low_power: f.low_power,
                flood_pct: f.flood_pct,
            })
            .collect();
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.vui
            .ui
            .ui
            .open_fleet(blueprints, docks, fleet, creative);
        self.sync_cursor();
    }

    /// 处理蓝图工坊与车队管理面板发出的指令（权限与 `/vehicle`、`map_docks.rs` 一致）。
    pub(in crate::voxel_app) fn handle_fleet_cmd(&mut self, cmd: FleetCmd) {
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        match cmd {
            FleetCmd::Deploy(id) => {
                if !creative {
                    return self.push_notice(tr("desk.flow.survival_needs_cheats"));
                }
                if let Some(session) = self.net.as_ref() {
                    session.send_server_command(format!("/vehicle {id}"));
                    self.vui.ui.ui.close();
                    self.sync_cursor();
                    return;
                }
                let feet = mw_player::cell_at(self.game.player().body.pos);
                let mut result = Err(String::new());
                for up in 0..=LIFT {
                    let at = BlockPos::new(feet.x, feet.y + coord(up), feet.z - coord(AHEAD));
                    result = self.game.build_vehicle(&id, at);
                    if result.is_ok() {
                        break;
                    }
                }
                match result {
                    Ok(_) => {
                        self.push_notice(tr_args("desk.exec.vehicle_built", &[("kind", &id)]));
                        self.vui.ui.ui.close();
                        self.sync_cursor();
                    }
                    Err(e) => self.push_notice(e),
                }
            }
            FleetCmd::CheckMaterials(id) => {
                let items = self.vui.ui.items();
                let inv = &self.vui.ui.player().inv;
                let Some(bp) = vehicle_blueprints().into_iter().find(|b| b.id == id) else {
                    return;
                };
                let missing: Vec<String> = bp
                    .parts
                    .into_iter()
                    .filter_map(|p| {
                        let short = p.key.split(':').nth(1).unwrap_or(&p.key);
                        let have = items.id(short).map_or(0, |iid| inv.count(iid));
                        (have < p.count)
                            .then(|| format!("{}×{}", part_label(&p.key, items), p.count - have))
                    })
                    .collect();
                if missing.is_empty() {
                    self.push_notice(tr("ui.fleet.mats_ready"));
                } else {
                    let list = missing.into_iter().take(4).collect::<Vec<_>>().join(" ");
                    self.push_notice(tr_args("ui.fleet.mats_missing", &[("list", &list)]));
                }
            }
            FleetCmd::VisitDock(number) => {
                let Some(dock) = self.game.docks().into_iter().find(|d| d.number == number) else {
                    return self.push_notice(tr("desk.exec.dock_none"));
                };
                if let Some(session) = self.net.as_ref() {
                    session.send_server_command(format!("/dock {}", dock.number));
                    self.vui.ui.ui.close();
                    self.sync_cursor();
                    return;
                }
                let name = tr(dock.name_key);
                let ok = self.game.visit_dock(&dock, creative);
                if ok {
                    self.vui.ui.ui.close();
                    self.sync_cursor();
                }
                self.push_notice(tr_args(
                    if ok {
                        "desk.map.dock_arrived"
                    } else {
                        "desk.map.dock_refused"
                    },
                    &[("name", &name)],
                ));
            }
        }
    }
}
