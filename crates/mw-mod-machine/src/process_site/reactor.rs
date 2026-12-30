//! 反应炉的炉温、加热负载与每 50 批的催化床供给。

use super::{ProcessStall, Unit};
use mw_machine::industry_chemistry::BATCHES_PER_CATALYST;
use mw_machine::{Furnace, FurnaceRecipe, FurnaceSpec, Machine, MachineView};
use mw_power::{LoadReq, Port, Power, PowerClient};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use std::sync::{LazyLock, Weak};

const COIL_MAX_DEGREES: [u32; 3] = [2000, 3000, 4500];
const MAX_TEMPERATURE_MD: u64 = COIL_MAX_DEGREES[COIL_MAX_DEGREES.len() - 1] as u64 * 1000;
const BATCHES: u64 = BATCHES_PER_CATALYST as u64;
const HEAT_POWER: Power = 40;
static TEMPERATURES: LazyLock<[(u32, u32); 2]> =
    LazyLock::new(mw_content::chem_reactor_temperatures);

/// 已开批数到已经启用的催化剂数量，第 1、51、101 批各开启下一份。
pub(super) fn charges(started: u64) -> u64 {
    started.div_ceil(BATCHES)
}

/// 扣完前缀后，还可开当前那份剩下的批次及库存催化剂覆盖的批次。
pub(super) fn budget(started: u64, available: u64) -> u64 {
    let unused = (BATCHES - started % BATCHES) % BATCHES;
    unused + available * BATCHES
}

pub(super) fn coil_ceiling(
    world: &dyn BlockAccess,
    coils: &[Option<mw_world::BlockId>; 3],
    pos: BlockPos,
) -> Option<u32> {
    let block = world.block(pos.offset([0, 1, 0]))?;
    coils
        .iter()
        .position(|&id| id == Some(block))
        .map(|i| COIL_MAX_DEGREES[i])
}

pub(super) fn coil_blocks(blocks: &dyn BlockRegistry) -> [Option<mw_world::BlockId>; 3] {
    mw_structure::chem_reactor_blueprint::COILS.map(|name| blocks.lookup(name))
}

pub(super) struct Reactor {
    pub(super) ceiling: u32,
    furnace: Furnace,
    anchored: bool,
}

impl Reactor {
    pub(super) fn for_blueprint(id: &str) -> Option<Self> {
        mw_structure::chem_reactor_blueprint::BLUEPRINTS
            .contains(&id)
            .then(Self::default)
    }

    fn default() -> Self {
        Self {
            ceiling: 0,
            furnace: Furnace::new(
                FurnaceSpec {
                    port: Port {
                        node: 0,
                        tier: 1,
                        width: 1,
                        seq: 2,
                    },
                    heat_power: HEAT_POWER,
                    stations: 0,
                    brick_every: 1,
                },
                FurnaceRecipe {
                    temp_deg: 0,
                    duration_ms: 1,
                    power: 0,
                },
            ),
            anchored: false,
        }
    }

    fn degrees(recipe_id: u32) -> u32 {
        TEMPERATURES
            .iter()
            .find_map(|&(id, degrees)| (id == recipe_id).then_some(degrees))
            .unwrap_or(0)
    }

    fn wanted(machine: &Machine) -> u32 {
        machine
            .ordered()
            .filter(|_| machine.remaining_batches() != 0)
            .map(|recipe| recipe.id)
            .or_else(|| machine.recipe_choice())
            .map_or(0, Self::degrees)
    }

    fn running(machine: &Machine) -> u32 {
        machine
            .batches()
            .iter()
            .map(|b| Self::degrees(b.recipe_id))
            .max()
            .unwrap_or(0)
    }

    fn target(&self, machine: &Machine) -> u32 {
        let requested = Self::wanted(machine);
        [requested, Self::running(machine)]
            .into_iter()
            .filter(|&degrees| degrees <= self.ceiling)
            .max()
            .unwrap_or(0)
    }

    pub(super) fn advance(&mut self, now: u64) {
        if !self.anchored {
            let mut state = self.furnace.capture();
            state.anchor = now;
            self.furnace.restore(state);
            self.anchored = true;
        }
        self.furnace.settle_temperature(now);
    }

    pub(super) fn millidegrees(&self) -> u64 {
        self.furnace.capture().temp_md
    }

    pub(super) fn restore_temperature(
        &mut self,
        ceiling: u32,
        millidegrees: u64,
    ) -> Result<(), String> {
        if ceiling != 0 && !COIL_MAX_DEGREES.contains(&ceiling) {
            return Err(format!("反应炉线圈温度上限无效：{ceiling}"));
        }
        // 换上低档线圈之后，高档时留下的余热仍然有效。
        if millidegrees > MAX_TEMPERATURE_MD {
            return Err(format!("反应炉存档炉温超出范围：{millidegrees} 毫度"));
        }
        let mut state = self.furnace.capture();
        state.temp_md = millidegrees;
        self.furnace.restore(state);
        self.ceiling = ceiling;
        Ok(())
    }

    pub(super) fn hold_running(&self, machine: &Machine) -> bool {
        let degrees = Self::running(machine);
        degrees > self.ceiling || degrees > self.furnace.temp_deg()
    }

    pub(super) fn stall(&self, machine: &Machine) -> Option<ProcessStall> {
        let degrees = Self::wanted(machine).max(Self::running(machine));
        if degrees > self.ceiling {
            return Some(ProcessStall::CoilTooCold);
        }
        (self.furnace.temp_deg() < degrees).then_some(ProcessStall::Heating)
    }

    pub(super) fn next_event(&self, now: u64) -> Option<u64> {
        TEMPERATURES
            .iter()
            .filter_map(|&(_, degrees)| self.furnace.temperature_event_ms(degrees))
            .chain(self.furnace.next_event_ms(now))
            .min()
    }

    fn order(furnace: &mut Furnace, target: u32) {
        // 零工位，只请求升温或保温。真实批次继续由工场持有。
        let _ = furnace.order(u64::from(target > 0), target);
    }
}

impl Unit {
    fn heating_target(&self) -> Option<(usize, u8, u32)> {
        let reactor = self.reactor.as_ref().filter(|_| self.formed)?;
        let node = self.energy_node?;
        let ctrl = self.ctrl_machine.as_ref().and_then(Weak::upgrade)?;
        let ctrl = ctrl.read().unwrap_or_else(|e| e.into_inner());
        if ctrl.is_remote_off() {
            return None;
        }
        Some((node, ctrl.tier(), reactor.target(&ctrl)))
    }

    pub(super) fn heating_load(&self, now: u64) -> Option<LoadReq> {
        let (node, tier, target) = self.heating_target()?;
        let mut furnace = self.reactor.as_ref()?.furnace.clone();
        Reactor::order(&mut furnace, target);
        let mut request = furnace.requests(now).into_iter().next()?;
        request.port.node = node;
        request.port.tier = tier;
        request.min_tier = tier;
        Some(request)
    }

    pub(super) fn apply_heating_grant(
        &mut self,
        now: u64,
        available: &mut impl Iterator<Item = Power>,
    ) {
        let target = self.heating_target().map_or(0, |(_, _, target)| target);
        if let Some(reactor) = &mut self.reactor {
            reactor.advance(now);
            Reactor::order(&mut reactor.furnace, target);
            let grant = (target > 0).then(|| available.next().unwrap_or(0));
            reactor.furnace.step(now, grant.as_slice());
        }
    }
}
