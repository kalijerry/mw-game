//! 装配线使用通用工艺结构的成形、口位和存档；每个入口只送自己的装配段。

mod diagnosis;
pub use diagnosis::AssemblyWait;

use super::{SharedState, Unit, PORT_ITEM_CAP};
use mw_machine::{Machine, Recipe};
use mw_power::{LoadReq, Power};
use mw_structure::{segmented_assembly_blueprint::ASSEMBLY_TIERS, PortKind};
use mw_world::BlockPos;
use std::sync::{Arc, RwLock, Weak};

const MAX_STAGES: usize = 7;

impl SharedState {
    pub(super) fn assembly_requests(&self) -> Vec<LoadReq> {
        let mut requests = Vec::new();
        for unit in self.units.values() {
            unit.assembly_requests(&mut requests);
        }
        requests
    }

    /// 按请求顺序消费装配段的供电，返回留给其余结构的部分。
    pub(super) fn assembly_step<'a>(
        &mut self,
        now_ms: u64,
        mut grants: &'a [Power],
    ) -> &'a [Power] {
        for unit in self
            .units
            .values_mut()
            .filter(|unit| unit.assembly.is_some())
        {
            unit.assembly_step(now_ms, &mut grants);
        }
        grants
    }
}

pub(super) fn is_assembly(id: &str) -> bool {
    ASSEMBLY_TIERS
        .iter()
        .any(|&(blueprint, _, _)| blueprint == id)
}

pub(crate) struct Assembly {
    recipes: Arc<[Recipe]>,
    last_ms: Option<u64>,
    powered: Vec<u64>,
}

impl Assembly {
    pub(super) fn new(recipes: Arc<[Recipe]>) -> Self {
        Self {
            recipes,
            last_ms: None,
            powered: Vec::with_capacity(MAX_STAGES),
        }
    }

    fn recipe_choices(&self, segments: u32, choice: Option<u32>) -> impl Iterator<Item = &Recipe> {
        self.recipes.iter().filter(move |recipe| {
            recipe.inputs.len() == segments as usize && choice.is_none_or(|id| id == recipe.id)
        })
    }

    fn recipe(&self, segments: u32, machine: &Machine) -> Option<&Recipe> {
        self.recipe_choices(segments, machine.recipe_choice())
            .find(|recipe| machine.assembly_can_start(recipe))
    }

    pub(super) fn set_input_capacity(&self, index: u8, port: &mut Machine) {
        for &(item, _) in self
            .recipes
            .iter()
            .filter_map(|recipe| recipe.inputs.get(usize::from(index)))
        {
            port.input.set_capacity(item, PORT_ITEM_CAP);
        }
    }
}

type Inlets = [Option<Arc<RwLock<Machine>>>; MAX_STAGES];

fn input(ports: &Inlets, stage: usize, item: u32, n: u32, take: bool) -> bool {
    let Some(port) = ports.get(stage).and_then(Option::as_ref) else {
        return false;
    };
    if take {
        let mut port = port.write().unwrap_or_else(|e| e.into_inner());
        if port.input.count(item) >= n {
            port.input.extract(item, n);
            return true;
        }
        false
    } else {
        port.read()
            .unwrap_or_else(|e| e.into_inner())
            .input
            .count(item)
            >= n
    }
}

impl Unit {
    pub(super) fn port_index(
        &self,
        controller: BlockPos,
        port: BlockPos,
        kind: PortKind,
        index: u8,
    ) -> u8 {
        if self.assembly.is_some() && kind == PortKind::ItemIn {
            // 每个口沿水平轴离控制器恰为段号，旋转后距离不变。
            let distance = controller
                .x
                .abs_diff(port.x)
                .max(controller.z.abs_diff(port.z));
            (distance as u8).saturating_sub(1)
        } else {
            index
        }
    }

    fn inlets(&self) -> Inlets {
        let mut inlets: Inlets = Default::default();
        for port in self
            .ports
            .iter()
            .filter(|port| port.kind == PortKind::ItemIn)
        {
            if let Some(slot) = inlets.get_mut(usize::from(port.index)) {
                *slot = port
                    .machine
                    .as_ref()
                    .filter(|handle| {
                        !self
                            .ctrl_machine
                            .as_ref()
                            .is_some_and(|ctrl| ctrl.ptr_eq(handle))
                    })
                    .and_then(Weak::upgrade);
            }
        }
        inlets
    }

    fn assembly_controller(&self) -> Option<Arc<RwLock<Machine>>> {
        self.ctrl_machine.as_ref().and_then(Weak::upgrade)
    }

    fn assembly_requests(&self, requests: &mut Vec<LoadReq>) {
        let Some((assembly, machine)) = self.assembly.as_ref().zip(self.assembly_controller())
        else {
            return;
        };
        if !self.formed || self.energy_node.is_none() {
            return;
        }
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        let mut loads = [machine.assembly_load(0, 0); MAX_STAGES];
        if machine.assembly_enabled() && machine.assembly_fits(self.segments) {
            for stage in machine
                .assembly_stages()
                .filter(|stage| stage.remaining_ms != 0)
            {
                loads[stage.index] = machine.assembly_load(stage.power, stage.tier);
            }
            if let Some(recipe) = assembly.recipe(self.segments, &machine) {
                let (item, n) = recipe.inputs[0];
                if input(&self.inlets(), 0, item, n, false) {
                    loads[0] = machine.assembly_load(recipe.modes[0].power, recipe.min_tier);
                }
            }
        }
        // Still use a stable slot per segment. Previously admitted downstream batches get
        // priority over a new head batch when the energy supply can only run part of the line.
        requests.extend(loads.into_iter().rev());
    }

    fn assembly_step(&mut self, now_ms: u64, grants: &mut &[Power]) {
        let machine = self.assembly_controller();
        let ports = self.inlets();
        let Some(assembly) = &mut self.assembly else {
            return;
        };
        assembly.last_ms = Some(now_ms);
        assembly.powered.clear();
        if !self.formed || self.energy_node.is_none() {
            return;
        }
        let Some(machine) = machine else {
            return;
        };
        let (line, rest) = grants.split_at(MAX_STAGES);
        *grants = rest;
        let grant = |stage: usize| line[MAX_STAGES - 1 - stage];
        let mut machine = machine.write().unwrap_or_else(|e| e.into_inner());
        if !machine.assembly_enabled() || !machine.assembly_fits(self.segments) {
            return;
        }
        assembly.powered.extend(
            machine
                .assembly_stages()
                .filter(|stage| stage.remaining_ms != 0 && grant(stage.index) == stage.power)
                .map(|stage| stage.seq),
        );
        if let Some(recipe) = assembly.recipe(self.segments, &machine) {
            let (item, n) = recipe.inputs[0];
            if grant(0) == recipe.modes[0].power && input(&ports, 0, item, n, true) {
                let seq = machine.assembly_start(recipe);
                assembly.powered.push(seq);
            }
        }
    }

    pub(super) fn assembly_deliver(&mut self, now_ms: u64) {
        let machine = self.assembly_controller();
        let ports = self.inlets();
        let Some(assembly) = &mut self.assembly else {
            return;
        };
        let elapsed = now_ms.saturating_sub(assembly.last_ms.replace(now_ms).unwrap_or(now_ms));
        let Some(machine) = machine else {
            assembly.powered.clear();
            return;
        };
        let mut machine = machine.write().unwrap_or_else(|e| e.into_inner());
        if self.formed
            && self.energy_node.is_some()
            && machine.assembly_enabled()
            && machine.assembly_fits(self.segments)
        {
            machine.assembly_deliver(
                &assembly.recipes,
                self.segments as usize,
                elapsed,
                &assembly.powered,
                |stage, item, n| input(&ports, stage, item, n, true),
            );
        }
        if elapsed > 0 {
            assembly.powered.clear();
        }
        drop(machine);
        if self.formed {
            self.transfer_out();
        }
    }

    pub(super) fn assembly_deadline(&self, now_ms: u64) -> Option<u64> {
        let (assembly, machine) = self.assembly.as_ref().zip(self.assembly_controller())?;
        let machine = machine.read().unwrap_or_else(|e| e.into_inner());
        let next = machine
            .assembly_stages()
            .filter(|stage| stage.remaining_ms > 0 && assembly.powered.contains(&stage.seq))
            .map(|stage| now_ms.saturating_add(stage.remaining_ms))
            .min();
        next
    }
}
