//! 分段装配批次的账本。普通机器批次存档同时保存已领料、进度与预留。

use crate::{Batch, ItemId, Machine, Mode, Recipe};
use mw_power::{LoadReq, Power};

/// 当前装配配方中每段的工时。
pub const ASSEMBLY_STAGE_MS: u64 = 4_000;

/// 已经领到本段原料的批次。
#[derive(Clone, Copy)]
pub struct AssemblyStage {
    /// 批次序号。
    pub seq: u64,
    /// 已开工批次的配方编号，换配方后仍用于本批次的下段领料。
    pub recipe_id: u32,
    /// 当前段，从零计数。
    pub index: usize,
    /// 完成本段还需要的通电时间。零表示已加工完，正在等待交接。
    pub remaining_ms: u64,
    /// 运行本段需要的功率。
    pub power: Power,
    /// 开工时固定的电压档位。
    pub tier: u8,
}

impl Machine {
    /// 结构宿主已负责成形和供电端子校验；这里检查玩家及设备停机信号。
    pub fn assembly_enabled(&self) -> bool {
        !self.paused && !self.remote_off && !self.unserved
    }

    /// 分段批次当前占用的工位，依批次先后排列。
    pub fn assembly_stages(&self) -> impl Iterator<Item = AssemblyStage> + '_ {
        self.batches.iter().filter_map(|batch| {
            let index = batch.inputs.len().checked_sub(1)?;
            let end_ms = (index as u64 + 1) * ASSEMBLY_STAGE_MS;
            Some(AssemblyStage {
                seq: batch.seq,
                recipe_id: batch.recipe_id,
                index,
                remaining_ms: end_ms.saturating_sub(batch.progress_ms),
                power: batch.mode.power,
                tier: batch.min_tier,
            })
        })
    }

    /// 缩短结构时暂停仍需要被拆掉的后段的批次。
    pub fn assembly_fits(&self, segments: u32) -> bool {
        let duration = u64::from(segments) * ASSEMBLY_STAGE_MS;
        self.batches
            .iter()
            .all(|batch| batch.mode.duration_ms <= duration)
    }

    /// 结构宿主用控制器的供电口及档位申请一段的负载。
    pub fn assembly_load(&self, demand: Power, min_tier: u8) -> LoadReq {
        LoadReq {
            id: 0,
            port: self.port,
            min_tier,
            demand,
        }
    }

    /// 首段空闲且可接这条配方，尚未核对原料与输出空间。
    pub fn assembly_can_accept(&self, recipe: &Recipe) -> bool {
        self.assembly_enabled()
            && recipe.min_tier <= self.tier
            && !self.is_withheld(recipe)
            && self.next_seq < u64::MAX
            && self.assembly_stages().all(|stage| stage.index != 0)
    }

    /// 首段接单前还须确认最终产物的预留空间。
    pub fn assembly_can_start(&self, recipe: &Recipe) -> bool {
        self.assembly_can_accept(recipe)
            && recipe
                .outputs
                .iter()
                .all(|&(item, n)| self.output.space(item) >= n)
    }

    /// 上述条件通过且首段已由入口领料，记账并返回这个新批次的序号。
    pub fn assembly_start(&mut self, recipe: &Recipe) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        for &(item, n) in &recipe.outputs {
            self.output.reserve(item, n);
        }
        let mode = Mode {
            duration_ms: recipe.inputs.len() as u64 * ASSEMBLY_STAGE_MS,
            power: recipe.modes[0].power,
        };
        self.batches.general().push(Batch {
            seq,
            recipe_id: recipe.id,
            min_tier: recipe.min_tier,
            mode,
            progress_ms: 0,
            inputs: vec![recipe.inputs[0]],
            outputs: recipe.outputs.clone(),
            fluid_in: Vec::new(),
            fluid_out: Vec::new(),
        });
        if let Some(order) = &mut self.order {
            if order.recipe.id == recipe.id {
                order.remaining = order.remaining.saturating_sub(1);
            }
        }
        seq
    }

    /// 先将刚过去的供电区间计入当前段，再提交完工和进行段间交接。
    ///
    /// 只有领料回调确认扣料成功才会进入下一段；任何堵塞都把批次留在原段。
    pub fn assembly_deliver(
        &mut self,
        recipes: &[Recipe],
        segment_count: usize,
        elapsed_ms: u64,
        powered: &[u64],
        mut take: impl FnMut(usize, ItemId, u32) -> bool,
    ) {
        let mut occupied = self
            .assembly_stages()
            .fold(0_u8, |mask, stage| mask | (1 << stage.index));
        let energy = &mut self.energy_used;
        let output = &mut self.output;
        self.batches.general().retain_mut(|batch| {
            let stage = batch.inputs.len() - 1;
            let end = (stage as u64 + 1) * ASSEMBLY_STAGE_MS;
            if powered.contains(&batch.seq) {
                let ms = elapsed_ms.min(end.saturating_sub(batch.progress_ms));
                batch.progress_ms += ms;
                *energy = energy.saturating_add(batch.mode.power.saturating_mul(ms));
            }
            if batch.progress_ms < end {
                return true;
            }
            if batch.progress_ms == batch.mode.duration_ms {
                occupied &= !(1 << stage);
                for &(item, n) in &batch.outputs {
                    output.commit(item, n);
                }
                return false;
            }
            let next = stage + 1;
            if next >= segment_count || occupied & (1 << next) != 0 {
                return true;
            }
            let Some((item, n)) = recipes
                .iter()
                .find(|recipe| recipe.id == batch.recipe_id)
                .and_then(|recipe| recipe.inputs.get(next).copied())
            else {
                return true;
            };
            if take(next, item, n) {
                batch.inputs.push((item, n));
                occupied = (occupied & !(1 << stage)) | (1 << next);
            }
            true
        });
    }
}
