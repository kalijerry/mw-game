//! 轴、电缆、物品管和流体管朝哪些方块画臂：判定跟着各宿主的实际登记走。

use crate::Industry;
use mw_mod_decay::DecaySite;
use mw_mod_dense::DenseSite;
use mw_mod_endgame_site as endgame;
use mw_mod_logistics::site::Containers;
use mw_mod_machine::{ProcessSite, ThermalSite};
use mw_mod_powerplant::PortBlocks as PowerPlantPorts;
use mw_mod_quantum::QuantumSite;
use mw_mod_storage::{PumpedSite, RiverSite, StorageSite};
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeSet;

/// 连接臂的取舍：传动轴、电缆、物品管和流体管都只朝各自列出的方块伸臂。
pub struct ArmRules {
    /// 接得了传动的方块（直传组）。
    pub drive: Vec<BlockId>,
    /// 接得了电缆的方块（连接组 0）。
    pub cable: Vec<BlockId>,
    /// 接得了物品管的方块（连接组 1）。
    pub item_pipe: Vec<BlockId>,
    /// 接得了流体管的方块（连接组 2）。
    pub fluid_pipe: Vec<BlockId>,
}

/// 管线上靠动力泵料的小型动力机。
const SMALL_DRIVER: &str = "base:small_driver";

fn push_variants(blocks: &dyn BlockRegistry, name: &str, out: &mut Vec<BlockId>) {
    let Some(first) = blocks.lookup(name) else {
        return;
    };
    let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
    out.extend((0..u32::from(turns)).map(|i| BlockId(first.0 + i)));
}

fn push_base_variants(blocks: &dyn BlockRegistry, short: &str, out: &mut Vec<BlockId>) {
    push_variants(blocks, &format!("base:{short}"), out);
}

fn dedup(list: &mut Vec<BlockId>) {
    list.sort_unstable_by_key(|id| id.0);
    list.dedup();
}

/// 按各宿主的实际登记算出 `blocks` 的连接臂取舍。
pub fn arm_rules(blocks: &dyn BlockRegistry) -> Result<ArmRules, String> {
    let mut industry = Industry::new_quiet(blocks)?;
    crate::current::register_charge_ports(&mut industry.shop.factory, blocks);
    let factory = &industry.shop.factory;
    let containers = Containers::new(blocks, 1);
    let tanks = containers.tanks_ref();
    let plant_ports = PowerPlantPorts::new(blocks);

    let mut cable = Vec::new();
    let mut item_pipe = ThermalSite::item_port_blocks(blocks);
    let mut fluid_pipe = Vec::new();

    // 这些口方块和控制器虽登记在 `factory.machines` 里，但不直接从本方块取电。
    let mut non_cable_machines: BTreeSet<BlockId> = BTreeSet::new();
    non_cable_machines.extend(ThermalSite::hatch_blocks(blocks));
    non_cable_machines.extend(plant_ports.hatch_blocks());
    non_cable_machines.extend(PowerPlantPorts::controller_blocks(blocks));
    non_cable_machines.extend(endgame::hatch_blocks(blocks));
    non_cable_machines.extend(ProcessSite::controller_blocks(blocks));
    for short in [
        crate::launch::BLOCKS.pad,
        crate::launch::BLOCKS.dock,
        crate::railway::STATION,
    ] {
        let mut ids = Vec::new();
        push_base_variants(blocks, short, &mut ids);
        non_cable_machines.extend(ids);
    }

    for id in (0..blocks.len() as u32).map(BlockId) {
        if containers.is_item_endpoint_block(id) {
            item_pipe.push(id);
        }
        if tanks.is_tank_block(id) {
            fluid_pipe.push(id);
        }
        if let Some(kind) = factory.machines.kind(id) {
            if kind.input_cap > 0 || kind.output_cap > 0 {
                item_pipe.push(id);
            }
            if !kind.tanks_in.is_empty() || !kind.tanks_out.is_empty() {
                fluid_pipe.push(id);
            }
            let engine = factory.is_shaft_engine(id);
            let power_term = factory.power.is_terminal(id);
            if !engine && !power_term && !non_cable_machines.contains(&id) {
                cable.push(id);
            }
        }
        // 发电机、流体发电机与储能接入电缆；轴引擎由电缆绕过（见 `cables/skeleton.rs`）。
        if factory.power.is_terminal(id) && !factory.is_shaft_engine(id) {
            cable.push(id);
        }
        if factory.is_cable_link_block(id) {
            cable.push(id);
        }
    }

    // 额外端子与各站点的独立电网端子。
    cable.extend(ThermalSite::terminal_blocks(blocks));
    cable.extend(plant_ports.power_blocks());
    cable.extend(StorageSite::energy_port_blocks(blocks));
    cable.extend(PumpedSite::terminal_blocks(blocks));
    cable.extend(RiverSite::terminal_blocks(blocks));
    cable.extend(endgame::terminal_blocks(blocks));
    cable.extend(DecaySite::terminal_blocks(blocks));
    cable.extend(DenseSite::terminal_blocks(blocks));
    cable.extend(QuantumSite::terminal_blocks(blocks));

    // 经 `CameraLoads` 贴电缆取电的宿主方块（含厂务统筹中耗电 > 0 的方块）。
    push_variants(blocks, mw_mod_camera::CAMERA_BLOCK, &mut cable);
    for short in crate::contract::BLOCKS {
        push_base_variants(blocks, short, &mut cable);
    }
    for short in [
        crate::highbay::DESK,
        crate::launch::BLOCKS.desk,
        crate::railway::SUBSTATION,
        crate::seaport::DESK,
        crate::tether::ANCHOR,
    ] {
        push_base_variants(blocks, short, &mut cable);
    }
    for (kind, short) in mw_works::Block::ALL {
        if kind.power() > 0 {
            push_base_variants(blocks, short, &mut cable);
        }
    }

    let mut drive = drive_takers(&industry, blocks);
    dedup(&mut drive);
    dedup(&mut cable);
    dedup(&mut item_pipe);
    dedup(&mut fluid_pipe);
    Ok(ArmRules {
        drive,
        cable,
        item_pipe,
        fluid_pipe,
    })
}

/// 能接传动的方块：传动件、机器、储能（见 [`mw_machine::Factory::takes_drive`]），
/// 加上宿主自己取电的炉子、能量口、传送带和小型动力机。发电机不在内。
fn drive_takers(industry: &Industry, blocks: &dyn BlockRegistry) -> Vec<BlockId> {
    let factory = &industry.shop.factory;
    let mut out: Vec<BlockId> = (0..blocks.len() as u32)
        .map(BlockId)
        .filter(|&id| factory.takes_drive(id))
        .collect();
    out.extend(industry.conveyor.driven_blocks());
    out.extend(ThermalSite::terminal_blocks(blocks));
    out.extend(blocks.lookup(SMALL_DRIVER));
    out
}
