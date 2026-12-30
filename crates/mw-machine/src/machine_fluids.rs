//! The fluid side of a machine: tanks matched to a recipe by position, room held
//! for running batches, and the source gate for recipes that pump from the ground.

use crate::gate::{Gate, GateRef};
use crate::machine::{Block, Machine};
use crate::recipe::{FluidId, Recipe};
use mw_logistics::store::Tank;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

impl Machine {
    /// Give the machine fluid tanks (ml). Empty tanks only; call once after `new`.
    pub fn with_tanks(mut self, inputs: &[u32], outputs: &[u32]) -> Self {
        let tank = |&c: &u32| Arc::new(RwLock::new(Tank::new(c)));
        self.tanks_in = inputs.iter().map(tank).collect();
        self.tanks_out = outputs.iter().map(tank).collect();
        self.reserved_out = vec![0; outputs.len()];
        self
    }

    /// Amount of output tank space held by this machine's running batches, in millilitres.
    pub fn output_tank_reserved(&self, index: usize) -> u32 {
        self.reserved_out.get(index).copied().unwrap_or(0)
    }

    /// 给机器设冷启动升温时间（毫秒）。
    pub fn with_warmup(mut self, ms: u64) -> Self {
        self.warmup_ms = ms;
        self
    }

    /// 给机器设换产清洗表：开一批表里的配方时，若釜里残料是另一条配方的，这批要多花清洗时间。
    pub fn with_flush(
        mut self,
        flush: std::sync::Arc<std::collections::BTreeMap<u32, u64>>,
    ) -> Self {
        self.flush = flush;
        self
    }

    /// 这批开工要多洗多久，并记下它留下的残料。
    pub(crate) fn take_flush(&mut self, recipe: u32) -> u64 {
        let Some(&ms) = self.flush.get(&recipe) else {
            return 0;
        };
        match self.residue.replace(recipe) {
            Some(last) if last != recipe => ms,
            _ => 0,
        }
    }

    /// 机床开工前的搬运和换产时间；顺手记下这次做的是什么。
    pub(crate) fn take_setup(&mut self, recipe: u32) -> u64 {
        let Some(layout) = self.layout else {
            return 0;
        };
        let changed = self.residue.replace(recipe).is_some_and(|l| l != recipe);
        mw_tolerance::overhead_ms(layout, changed)
    }

    /// 给机器设挑环境的配方。
    pub fn with_standoff(mut self, recipes: std::sync::Arc<crate::Standoff>) -> Self {
        self.standoff = recipes;
        self
    }

    /// 有没有要拉开距离的配方。
    pub fn has_standoff(&self) -> bool {
        !self.standoff.crowd.is_empty()
    }

    /// 隔离区是否挤着别的机器，由宿主按摆法设定；只拦之后开工的批次。
    pub fn set_crowded(&mut self, crowded: bool) {
        self.crowded = crowded;
    }

    /// 见 [`Machine::set_crowded`]。
    pub fn crowded(&self) -> bool {
        self.crowded
    }

    /// 有没有看冷热的配方。
    pub fn has_climate(&self) -> bool {
        !self.standoff.steady.is_empty() || !self.standoff.drift.is_empty()
    }

    /// 附近是否有热源，由宿主按摆法设定；只影响之后开工的批次。
    pub fn set_unsteady(&mut self, unsteady: bool) {
        self.unsteady = unsteady;
    }

    /// 见 [`Machine::set_unsteady`]。
    pub fn unsteady(&self) -> bool {
        self.unsteady
    }

    /// 在制批次里有没有热源旁开工的降级批次。
    pub fn drifting(&self) -> bool {
        (self.batches.iter()).any(|b| self.standoff.drift.contains(&b.recipe_id))
    }

    /// 这条配方在现在的冷热下能不能做：恒温做法怕热源，降级做法只在有热源时走。
    pub fn suits_climate(&self, recipe: u32) -> bool {
        let barred = match self.unsteady {
            true => &self.standoff.steady,
            false => &self.standoff.drift,
        };
        !barred.contains(&recipe)
    }

    /// 给机器设能借邻炉热量的配方。
    pub fn with_heat_links(
        mut self,
        recipes: std::sync::Arc<std::collections::BTreeSet<u32>>,
    ) -> Self {
        self.heat_recipes = recipes;
        self
    }

    /// 有没有能借热的配方。
    pub fn has_heat_links(&self) -> bool {
        !self.heat_recipes.is_empty()
    }

    /// 旁边有没有热源，由宿主按摆法设定；只影响之后开工的批次。
    pub fn set_heat_linked(&mut self, linked: bool) {
        self.heat_linked = linked;
    }

    /// 见 [`Machine::set_heat_linked`]。
    pub fn heat_linked(&self) -> bool {
        self.heat_linked
    }

    /// 借到热的批次工时缩到四分之三。
    pub(crate) fn warmed(&self, recipe: u32, duration_ms: u64) -> u64 {
        if self.heat_linked && self.heat_recipes.contains(&recipe) {
            (duration_ms * 3 / 4).max(1)
        } else {
            duration_ms
        }
    }

    /// Connect source recipes to the world's gate, for the block at `pos`.
    pub fn set_gate(&mut self, gate: Gate, pos: BlockPos) {
        self.gate = Some(GateRef { gate, pos });
    }

    /// Detach any source gate bound to this machine.
    pub fn clear_gate(&mut self) {
        self.gate = None;
    }

    /// Whether a source gate is attached to this machine.
    pub fn has_gate(&self) -> bool {
        self.gate.is_some()
    }
}

/// Move as much fluid as fits from `src` to `dst` without spilling or mixing fluids.
///
/// Acquires both write locks in `Arc` pointer order so concurrent opposite-direction
/// calls cannot deadlock or lose fluid between checking capacity and filling.
pub fn transfer_tank(src: &Arc<RwLock<Tank>>, dst: &Arc<RwLock<Tank>>) -> u32 {
    if Arc::ptr_eq(src, dst) {
        return 0;
    }
    let src_addr = Arc::as_ptr(src) as usize;
    let dst_addr = Arc::as_ptr(dst) as usize;
    let (mut s, mut d);
    if src_addr < dst_addr {
        s = src.write().unwrap_or_else(|e| e.into_inner());
        d = dst.write().unwrap_or_else(|e| e.into_inner());
    } else {
        d = dst.write().unwrap_or_else(|e| e.into_inner());
        s = src.write().unwrap_or_else(|e| e.into_inner());
    }
    let Some((fluid, avail)) = s.contents() else {
        return 0;
    };
    if avail == 0 {
        return 0;
    }
    let space = match d.contents() {
        Some((f, _)) if f != fluid => 0,
        _ => d.space(),
    };
    let want = avail.min(space);
    if want == 0 {
        return 0;
    }
    let Some((f, drained)) = s.drain(want) else {
        return 0;
    };
    if drained == 0 {
        return 0;
    }
    let put = d.fill(f, drained).unwrap_or(0);
    if put < drained {
        let refunded = s.fill(f, drained - put).unwrap_or(0);
        debug_assert_eq!(refunded, drained - put, "refund to locked source tank");
    }
    put
}

impl Machine {
    /// Fluids held now, for the caller to hand back when the machine is broken.
    pub fn fluids(&self) -> Vec<(FluidId, u32)> {
        let held = self.tanks_in.iter().chain(&self.tanks_out);
        let running = self.batches.iter().flat_map(|b| b.fluid_in.iter().copied());
        held.filter_map(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
            .chain(running)
            .collect()
    }

    /// How many batches of `recipe` the tanks allow, or why none.
    pub(crate) fn fluid_limit(&self, recipe: &Recipe) -> Result<u64, Block> {
        let mut n = u64::MAX;
        for (i, &(f, k)) in recipe.fluids.inputs.iter().enumerate() {
            let have = match self
                .tanks_in
                .get(i)
                .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents())
            {
                Some((tf, a)) if tf == f => a,
                _ => 0,
            };
            let fit = u64::from(have / k.max(1));
            if fit == 0 {
                return Err(Block::MissingFluid(f));
            }
            n = n.min(fit);
        }
        for (i, &(f, k)) in recipe.fluids.outputs.iter().enumerate() {
            let room = self.fluid_output_room(i, f).ok_or(Block::FluidFull(f))?;
            let fit = u64::from(room / k.max(1));
            if fit == 0 {
                return Err(Block::FluidFull(f));
            }
            n = n.min(fit);
        }
        Ok(n)
    }

    pub(crate) fn fluid_output_room(&self, index: usize, fluid: FluidId) -> Option<u32> {
        let tank = self
            .tanks_out
            .get(index)?
            .read()
            .unwrap_or_else(|e| e.into_inner());
        if tank.contents().is_some_and(|(held, _)| held != fluid) {
            return Some(0);
        }
        Some(tank.space().saturating_sub(self.reserved_out[index]))
    }

    /// Tell the gate, if any, what time the coming batches start at.
    pub(crate) fn gate_clock(&self, now_ms: u64) {
        if let Some(g) = &self.gate {
            g.gate.write().unwrap_or_else(|e| e.into_inner()).at(now_ms);
        }
    }

    /// Start one batch on the tanks: draw inputs, hold output room, and return the
    /// outputs the batch will really deliver. A source recipe takes what the
    /// gate grants; without a gate it is unlimited. Room was checked for the
    /// full amount, so less always fits.
    pub(crate) fn take_fluids(&mut self, recipe: &Recipe) -> Vec<(FluidId, u32)> {
        for (i, &(_, k)) in recipe.fluids.inputs.iter().enumerate() {
            self.tanks_in[i]
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .drain(k);
        }
        let out: Vec<(FluidId, u32)> = match (&self.gate, recipe.fluids.source) {
            (Some(g), true) => recipe
                .fluids
                .outputs
                .iter()
                .map(|&(f, k)| {
                    let got = g
                        .gate
                        .write()
                        .unwrap_or_else(|e| e.into_inner())
                        .draw(g.pos, f, k)
                        .min(k);
                    (f, got)
                })
                .collect(),
            _ => recipe.fluids.outputs.clone(),
        };
        for (i, &(_, k)) in out.iter().enumerate() {
            self.reserved_out[i] += k;
        }
        out
    }
}
