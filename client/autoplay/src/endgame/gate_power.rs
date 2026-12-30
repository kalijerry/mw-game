//! 跃迁门专用升压布线：五档电缆从吊机与冷源车之间引出。

use super::{TOOLS, WARP_GATE_CORE, WARP_POWER_TIER};
use crate::bot::Bot;
use crate::power::{cable_for_tier, FLAT};
use crate::rigs::strip_ns;
use crate::sense::SIDES;
use mw_world::block::AIR;
use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

mod install;
mod supply;
pub(super) use supply::GateSupply;

// 两格站位留在线路一侧，第一台变压器从工装圈外开始摆。
const EXIT: i32 = 4;
type Direction = [i32; 3];

struct Part {
    item: &'static str,
    at: BlockPos,
    cells: Vec<BlockPos>,
}

struct Route {
    dir: Direction,
    // 从门到发电机的电气顺序，便于核对段与段之间的接触。
    line: Vec<Part>,
    companions: Vec<Part>,
    sources: Option<[Part; 2]>,
}

fn along(at: BlockPos, dir: Direction, distance: i32) -> BlockPos {
    at.offset(dir.map(|n| n * distance))
}

fn lead(gate: BlockPos, dir: Direction, side: Direction) -> Vec<BlockPos> {
    let first = along(gate, dir, 1);
    let corner = first.offset(side);
    std::iter::once(first)
        .chain((0..EXIT).map(|step| along(corner, dir, step)))
        .collect()
}

fn neighbors(at: BlockPos) -> impl Iterator<Item = BlockPos> {
    SIDES.into_iter().map(move |side| at.offset(side))
}

fn cable_tier(name: &str) -> Option<u8> {
    let key = strip_ns(name);
    match key {
        "cable" => Some(1),
        "sc_cable_ln2_t6" | "sc_cable_lhe_t6" => Some(6),
        "cable_support"
        | "cable_junction"
        | "grid_switch"
        | "zone_breaker"
        | "grid_meter"
        | "star_forge_energy_port_t7" => Some(7),
        _ => {
            if let Some(tier) = key.strip_prefix("cable_t") {
                return tier.parse::<u8>().ok().filter(|tier| *tier <= 7);
            }
            let (tier, width) = key.strip_prefix("energy_port_t")?.split_once('_')?;
            tier.parse::<u8>()
                .ok()
                .filter(|tier| (1..=7).contains(tier) && matches!(width, "w1" | "w2" | "w4"))
        }
    }
}

fn is_grid_block(name: &str) -> bool {
    let key = strip_ns(name);
    cable_tier(name).is_some()
        || key.contains("generator")
        || key.contains("turbine")
        || key.contains("busbar")
        || key.starts_with("transformer_t")
        || [
            "battery_",
            "steam_engine_",
            "waterwheel_",
            "solar_panel_",
            "heat_recovery_",
            "hrsg_",
            "geothermal_well_",
            "incinerator_",
            "enriched_reactor_controller_",
            "combustion_chamber_controller_",
            "fuel_cell_controller_",
            "flywheel_",
            "salt_heat_store_",
            "energy_vault_",
            "hand_crank_",
        ]
        .iter()
        .any(|&prefix| key.starts_with(prefix))
        || matches!(
            key,
            "animal_capstan"
                | "overshot_wheel"
                | "wind_hub"
                | "creative_source"
                | "omni_instrument"
                | "grid_diode"
        )
}

fn tool_column(gate: BlockPos, p: BlockPos) -> bool {
    let delta = (p.x - gate.x, p.z - gate.z);
    TOOLS
        .iter()
        .flat_map(|(_, offsets)| offsets)
        .any(|off| delta == (Coord::from(off[0]), Coord::from(off[2])))
}

fn touches(from: &Part, to: &Part) -> bool {
    from.cells
        .iter()
        .copied()
        .flat_map(neighbors)
        .any(|p| to.cells.contains(&p))
}

fn continuous_line(line: &[Part]) -> bool {
    if !line.windows(2).all(|pair| {
        let [from, to] = [cable_tier(pair[0].item), cable_tier(pair[1].item)];
        touches(&pair[0], &pair[1]) && (from.is_none() || to.is_none() || from == to)
    }) {
        return false;
    }
    // 变压器可从任一占格六面取线。不同档的电缆相贴也会短接分段。
    !line.iter().enumerate().any(|(index, part)| {
        line.iter().skip(index + 2).any(|other| {
            (cable_tier(part.item).is_some() || cable_tier(other.item).is_some())
                && touches(part, other)
        })
    })
}

impl Route {
    fn build(
        bot: &Bot,
        gate: BlockPos,
        dir: Direction,
        side: Direction,
        legacy: bool,
    ) -> Option<Self> {
        let chain = bot.wire_plan(WARP_GATE_CORE, dir);
        let gate_cable = cable_for_tier(WARP_POWER_TIER);
        // 首段确定了共享升压表的档位。工位表不可用时它会回退到一档。
        if chain.first()?.item != gate_cable {
            return None;
        }
        let placement = |item: &'static str, at: BlockPos| Part {
            item,
            at,
            cells: bot
                .link_cells(item, dir)
                .into_iter()
                .map(|offset| at.offset(offset))
                .collect(),
        };
        let mut spur = lead(gate, dir, side);
        let exit = spur.pop().expect("跃迁门引线有出口");
        let origin = along(exit, dir, -1);
        let mut line: Vec<_> = spur
            .into_iter()
            .map(|at| placement(gate_cable, at))
            .collect();
        let mut companions = Vec::new();
        for link in chain
            .into_iter()
            .take_while(|link| legacy || link.item != "transformer_t3")
        {
            let at = along(origin, dir, link.step);
            line.push(placement(link.item, at));
            companions.extend(
                bot.companion_spots(link.item, at, dir)
                    .into_iter()
                    .map(|(item, at)| placement(item, at)),
            );
        }
        let sources = if legacy {
            None
        } else {
            // 两台三档源共用一条三档线，绕过三档变压器和二档线的低容量。
            let tail = line.last()?;
            if tail.item != cable_for_tier(3) {
                return None;
            }
            let tap = along(tail.at, dir, 1);
            line.push(placement(cable_for_tier(3), tap));
            Some(
                [side, side.map(|n| -n)].map(|side| placement(supply::GENERATOR, tap.offset(side))),
            )
        };
        Some(Self {
            dir,
            line,
            companions,
            sources,
        })
    }

    fn source_parts(&self) -> impl Iterator<Item = &Part> {
        self.sources.iter().flatten()
    }

    fn placement_order(&self) -> impl Iterator<Item = &Part> {
        self.source_parts()
            .chain(self.line[EXIT as usize..].iter().rev())
            .chain(&self.companions)
            .chain(self.line[..EXIT as usize].iter().rev())
    }

    fn fits(&self, bot: &Bot, gate: BlockPos) -> bool {
        let mut occupied = BTreeSet::new();
        for part in self.placement_order() {
            let installed = bot.check_gate_part(part).is_ok();
            if (!installed && !bot.stands(part.at))
                || part.cells.iter().any(|&p| {
                    p == gate
                        || tool_column(gate, p)
                        || !occupied.insert(p)
                        || (!installed && bot.game.block(p) != Some(AIR))
                        || p.y == part.at.y && !bot.is_solid(p.offset([0, -1, 0]))
                })
            {
                return false;
            }
            if !installed
                && part.cells.len() > 1
                && ![2, 3].into_iter().any(|back| {
                    let stance = along(part.at, self.dir, -back);
                    bot.stands(stance)
                        && !occupied.contains(&stance)
                        && !occupied.contains(&stance.offset([0, 1, 0]))
                })
            {
                return false;
            }
        }
        let clear_entry = FLAT.into_iter().map(|side| gate.offset(side)).any(|p| {
            bot.stands(p) && !occupied.contains(&p) && !occupied.contains(&p.offset([0, 1, 0]))
        });
        clear_entry && self.connected(bot)
    }

    fn connected(&self, bot: &Bot) -> bool {
        continuous_line(&self.line)
            && self.source_parts().all(|source| {
                self.line.last().is_some_and(|tap| touches(source, tap))
                    && self.line.iter().rev().skip(1).all(|p| !touches(p, source))
            })
            && self.line.iter().chain(self.source_parts()).all(|part| {
                part.cells.iter().copied().flat_map(neighbors).all(|p| {
                    self.line
                        .iter()
                        .chain(self.source_parts())
                        .any(|own| own.cells.contains(&p))
                        || (bot.game.block(p).is_some()
                            && !is_grid_block(bot.name(bot.game.machine_home(p))))
                })
            })
    }
}

#[cfg(test)]
mod tests;
