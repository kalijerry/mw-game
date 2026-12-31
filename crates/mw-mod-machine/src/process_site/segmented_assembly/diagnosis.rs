//! 从当前批次和入口读取装配线的等待原因，不改变工位或库存。

use super::{Inlets, Unit, MAX_STAGES};
use mw_machine::{ItemId, Machine};

/// 分段装配线控制器报告的一个等待原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssemblyWait {
    /// 进入该段所需的原料不足。
    Missing {
        /// 实际段号，从一计数。
        stage: usize,
        /// 所缺物品编号。
        item: ItemId,
        /// 该段入口的现量。
        have: u32,
        /// 该段一批所需的数量。
        need: u32,
    },
    /// 下游段仍有批次，上游已加工完的批次留在原段。
    Occupied {
        /// 被占用的实际段号，从一计数。
        stage: usize,
    },
    /// 首段没有足够的成品缓冲空间可预留一批产物。
    OutputSpace,
    /// 选定的配方要的段数和这条线的段数不一样，开不了工。
    Length {
        /// 选定配方需要的段数。
        need: usize,
    },
}

fn missing(ports: &Inlets, index: usize, item: ItemId, need: u32) -> Option<AssemblyWait> {
    let port = ports.get(index)?.as_ref()?;
    let have = port
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .input
        .count(item);
    (have < need).then_some(AssemblyWait::Missing {
        stage: index + 1,
        item,
        have,
        need,
    })
}

impl Unit {
    pub(in crate::process_site) fn assembly_wait(&self) -> Option<AssemblyWait> {
        let assembly = self.assembly.as_ref()?;
        if !self.formed || self.energy_node.is_none() {
            return None;
        }
        let controller = self.assembly_controller()?;
        let machine = controller.read().unwrap_or_else(|e| e.into_inner());
        if !machine.assembly_enabled() || !machine.assembly_fits(self.segments) {
            return None;
        }

        let ports = self.inlets();
        let mut stages = [None; MAX_STAGES];
        for stage in machine.assembly_stages() {
            if let Some(slot) = stages.get_mut(stage.index) {
                *slot = Some(stage);
            }
        }

        let mut occupied = None;
        // 从线尾往线头看，优先找真正缺料的下游段。
        for (index, stage) in stages.iter().enumerate().rev() {
            let Some(stage) = stage.filter(|stage| stage.remaining_ms == 0) else {
                continue;
            };
            let next = index + 1;
            if next >= self.segments as usize {
                continue;
            }
            let Some((item, need)) = assembly
                .recipes
                .iter()
                .find(|recipe| recipe.id == stage.recipe_id)
                .and_then(|recipe| recipe.inputs.get(next).copied())
            else {
                continue;
            };
            if stages.get(next).is_some_and(Option::is_some) {
                occupied.get_or_insert(AssemblyWait::Occupied { stage: next + 1 });
            } else if let Some(wait) = missing(&ports, next, item, need) {
                return Some(wait);
            }
        }

        occupied.or_else(|| self.assembly_head_wait(&machine, &ports))
    }

    fn assembly_head_wait(&self, machine: &Machine, ports: &Inlets) -> Option<AssemblyWait> {
        let assembly = self.assembly.as_ref()?;
        let choice = machine.recipe_choice();
        if let Some(recipe) = assembly.recipes.iter().find(|r| Some(r.id) == choice) {
            let need = recipe.inputs.len();
            if need != self.segments as usize {
                return Some(AssemblyWait::Length { need });
            }
        }
        // 和开工一样，优先选第一条能预留输出的配方。
        if let Some(recipe) = assembly.recipe(self.segments, machine) {
            let (item, need) = recipe.inputs[0];
            return missing(ports, 0, item, need);
        }
        assembly
            .recipe_choices(self.segments, machine.recipe_choice())
            .any(|recipe| machine.assembly_can_accept(recipe))
            .then_some(AssemblyWait::OutputSpace)
    }
}
