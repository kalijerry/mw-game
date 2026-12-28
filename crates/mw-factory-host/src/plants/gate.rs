//! 跃迁门工程在各厂扩出来的专用线：每座有工序的厂一台，用自家最好的产品做出一件分段组件。
//! 除工装件外每批按良率同时出一件正品和一件降档件（确定性，不掷随机数）。组件出厂后
//! 在装配机里预拼成扇区件，再运到门上吊装。数值都是暂定。

use super::{Plant, Step};
use mw_mod_plant::Module;

/// 三样配套都要：大件进出。
const FULL: &[Module] = &[Module::Control, Module::Power, Module::Loader];

/// 专用线共有的部分。
const LINE: Step = Step {
    tier: 7,
    ms: 30_000,
    power: 600,
    modules: FULL,
    ..Step::EMPTY
};

/// `(厂房类型名, 专用线)`。
pub(super) const LINES: [(&str, Step); 19] = [
    (
        "steel",
        Step {
            block: "gate_line_steel",
            inputs: &[("plate_steel", 32), ("rod_steel", 16)],
            fluids_in: &[("molten_titanium", 800)],
            outputs: &[("warp_truss", 1), ("warp_truss_b", 1)],
            ..LINE
        },
    ),
    (
        "cement",
        Step {
            block: "gate_line_cement",
            inputs: &[("concrete", 48), ("plate_rubber", 8)],
            fluids_in: &[("bitumen", 400)],
            outputs: &[("warp_footing", 1), ("warp_footing_b", 1)],
            ..LINE
        },
    ),
    (
        "alum",
        Step {
            block: "gate_line_alum",
            inputs: &[("profile_aluminum", 32), ("plate_tungsten", 4)],
            outputs: &[("warp_ring_rail", 1), ("warp_ring_rail_b", 1)],
            ..LINE
        },
    ),
    (
        "glass",
        Step {
            block: "gate_line_glass",
            inputs: &[("substrate_glass", 16), ("profile_aluminum", 4)],
            fluids_in: &[("molten_silver", 400)],
            outputs: &[("warp_window", 1), ("warp_window_b", 1)],
            ..LINE
        },
    ),
    (
        "ship",
        Step {
            block: "gate_line_ship",
            inputs: &[("hull_joined", 2), ("plate_titanium", 16)],
            outputs: &[("warp_hull", 1), ("warp_hull_b", 1)],
            ..LINE
        },
    ),
    (
        "copper",
        Step {
            block: "gate_line_copper",
            inputs: &[("copper_busbar", 32), ("wire_silver", 8)],
            fluids_in: &[("sulfuric_acid", 500)],
            outputs: &[("warp_bus", 1), ("warp_bus_b", 1)],
            ..LINE
        },
    ),
    (
        "battery",
        Step {
            block: "gate_line_battery",
            inputs: &[
                ("battery_pack_t2", 4),
                ("plate_aluminum", 8),
                ("cable_t5", 4),
            ],
            outputs: &[("warp_reserve", 1), ("warp_reserve_b", 1)],
            ..LINE
        },
    ),
    (
        "solar",
        Step {
            block: "gate_line_solar",
            inputs: &[("solar_panel_t3", 4), ("profile_aluminum", 8)],
            outputs: &[("warp_trickle", 1), ("warp_trickle_b", 1)],
            ..LINE
        },
    ),
    (
        "refinery",
        Step {
            block: "gate_line_refinery",
            inputs: &[
                ("plate_rubber", 32),
                ("star_core_fuel", 2),
                ("casing_t5", 1),
            ],
            outputs: &[("warp_fuel_gland", 1), ("warp_fuel_gland_b", 1)],
            ..LINE
        },
    ),
    (
        "water",
        Step {
            block: "gate_line_water",
            inputs: &[("casing_t5", 2), ("plate_titanium", 8)],
            fluids_in: &[("distilled_water", 8000)],
            outputs: &[("warp_cold", 1), ("warp_cold_b", 1)],
            ..LINE
        },
    ),
    (
        "pack",
        Step {
            block: "gate_line_pack",
            inputs: &[("ic_g4", 8), ("control_board_t3", 4), ("plate_aluminum", 4)],
            outputs: &[("warp_logic", 1), ("warp_logic_b", 1)],
            ..LINE
        },
    ),
    (
        "pcb",
        Step {
            block: "gate_line_pcb",
            inputs: &[("control_board_t5", 8), ("copper_plate", 8)],
            fluids_in: &[("molten_solder", 400)],
            outputs: &[("warp_field_board", 1), ("warp_field_board_b", 1)],
            ..LINE
        },
    ),
    (
        "display",
        Step {
            block: "gate_line_display",
            inputs: &[
                ("display_panel_fine", 4),
                ("ic_g3", 4),
                ("plate_aluminum", 8),
            ],
            outputs: &[("warp_console", 1), ("warp_console_b", 1)],
            ..LINE
        },
    ),
    (
        "data",
        Step {
            block: "gate_line_datacenter",
            inputs: &[("server_node", 2), ("plate_steel", 8)],
            fluids_in: &[("distilled_water", 2000), ("light_oil", 500)],
            outputs: &[("warp_solver", 1), ("warp_solver_b", 1)],
            ..LINE
        },
    ),
    (
        "wafer",
        Step {
            block: "gate_line_silicon",
            inputs: &[("photomask", 2), ("wafer_filmed", 16)],
            outputs: &[("warp_grating", 1), ("warp_grating_b", 1)],
            ..LINE
        },
    ),
    (
        "robot",
        Step {
            block: "gate_line_robot",
            inputs: &[
                ("robot_builder", 1),
                ("sensor_head", 4),
                ("joint_module", 8),
            ],
            outputs: &[("warp_aligner", 1), ("warp_rigger", 1)],
            ..LINE
        },
    ),
    (
        "car",
        Step {
            block: "gate_line_car",
            inputs: &[
                ("vehicle_engine", 2),
                ("vehicle_wheel", 8),
                ("plate_steel", 16),
            ],
            outputs: &[("warp_hauler", 1)],
            ..LINE
        },
    ),
    (
        "rocket",
        Step {
            block: "gate_line_rocket",
            inputs: &[("rocket_carrier", 1), ("propellant_can", 4)],
            outputs: &[("warp_pusher", 1)],
            ..LINE
        },
    ),
    (
        "air",
        Step {
            block: "gate_line_air",
            inputs: &[("vehicle_gyro", 2), ("vehicle_wing", 2)],
            outputs: &[("warp_lifter", 1)],
            ..LINE
        },
    ),
];

impl Plant {
    /// 本厂全部工序：自家的，加上跃迁门的专用线。
    pub(super) fn all_steps(&self) -> impl Iterator<Item = &'static Step> {
        let name = self.name;
        let line = LINES.iter().filter(move |(plant, _)| *plant == name);
        let line = line.map(|(_, step)| step);
        self.steps
            .iter()
            .chain(line)
            .chain(super::retrofit::steps(name))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::LINES;

    /// 精简物品表里要补上的门上组件。
    pub(in crate::plants) fn piece_items() -> String {
        let one = |k: &str| format!(r#"{{"key": "{k}", "name": "{k}", "category": "material"}},"#);
        let good = mw_content::GATE_PIECES.iter().map(|p| p.0.to_owned());
        let down = good.clone().take(15).map(|k| format!("{k}_b"));
        good.chain(down).map(|k| one(&k)).collect()
    }

    #[test]
    fn every_line_belongs_to_a_plant() {
        for (name, _) in LINES {
            let found = super::super::PLANTS.iter().any(|p| p.name == name);
            assert!(found, "没有叫 {name} 的厂");
        }
    }
}
