//! 自动化注魔/炼金多方块纯规则状态机：自动投料、失稳阻断与中止回滚、成品与副产回收。
//!
//! 全部使用整数运算与游戏毫秒时间，不含随机与墙钟；相同输入在任意时间切分下得到一致状态。
//! 每一份材料与谐质严格只归属一处（在制、待回收成品、或待回收回滚），不丢失也不复制。

use crate::essence::{Essence, Spectrum};
use crate::infusion::{Infusion, MAX_SIDE};
pub use crate::magic_alchemy_stability::{
    evaluate_stability, InstabilityRisk, MultiblockStability, StabilizerSpec, HIGH_DEFICIT_MAX,
    MILD_DEFICIT_MAX, STABILIZER_T1_BONUS, STABILIZER_T1_POWER, STABILIZER_T2_BONUS,
    STABILIZER_T2_POWER,
};
pub use crate::magic_alchemy_types::{
    AbortReason, AlchemyRecipe, FeedResult, MultiblockError, MultiblockPhase, MultiblockView,
    OutputBatch, RollbackBatch,
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActiveJob {
    recipe: AlchemyRecipe,
    main_loaded: bool,
    side_loaded: [bool; MAX_SIDE],
    infusion: Infusion,
}

impl ActiveJob {
    fn items_loaded(&self) -> bool {
        let sides = self
            .recipe
            .side
            .iter()
            .zip(self.side_loaded.iter())
            .all(|(want, loaded)| want.is_none() || *loaded);
        self.main_loaded && sides
    }

    fn all_ready(&self) -> bool {
        self.items_loaded() && self.infusion.done()
    }

    fn stability(&self, stabilizer_bonus: i32) -> MultiblockStability {
        let side: [Option<&str>; MAX_SIDE] =
            std::array::from_fn(|i| self.recipe.side[i].as_deref());
        evaluate_stability(&side, self.recipe.required_stability, stabilizer_bonus)
    }

    fn drain_rollback(self) -> RollbackBatch {
        let mut items = Vec::new();
        if self.main_loaded {
            items.push((self.recipe.main_item, 1));
        }
        for (slot, loaded) in self.recipe.side.into_iter().zip(self.side_loaded) {
            if let (true, Some(key)) = (loaded, slot) {
                items.push((key, 1));
            }
        }
        let missing = self.infusion.missing();
        let mut essence = Spectrum::default();
        for e in Essence::ALL {
            essence[e] = self.recipe.essence_need[e] - missing[e];
        }
        RollbackBatch { items, essence }
    }
}

/// 自动化注魔/炼金多方块状态机。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlchemyMultiblock {
    phase: MultiblockPhase,
    stabilizer_bonus: i32,
    active: Option<ActiveJob>,
    outputs: OutputBatch,
    rollback: RollbackBatch,
}

impl AlchemyMultiblock {
    /// 创建空闲状态机，并指定当前科技稳定器总压制值。
    pub fn new(stabilizer_bonus: i32) -> AlchemyMultiblock {
        AlchemyMultiblock {
            phase: MultiblockPhase::Idle,
            stabilizer_bonus: stabilizer_bonus.max(0),
            active: None,
            outputs: OutputBatch::default(),
            rollback: RollbackBatch::default(),
        }
    }

    /// 当前阶段。
    pub fn phase(&self) -> MultiblockPhase {
        self.phase
    }

    /// 当前科技稳定器压制值。
    pub fn stabilizer_bonus(&self) -> i32 {
        self.stabilizer_bonus
    }

    /// 更新实时稳定器压制值（例如供电波动或增减稳定器）。
    pub fn set_stabilizer_bonus(&mut self, bonus: i32) {
        self.stabilizer_bonus = bonus.max(0);
    }

    /// 启动新配方；若当前忙碌或综合稳定度处于危急失稳则拒绝。
    pub fn start(&mut self, recipe: AlchemyRecipe) -> Result<MultiblockStability, MultiblockError> {
        if self.phase != MultiblockPhase::Idle {
            return Err(MultiblockError::Busy);
        }
        let side: [Option<&str>; MAX_SIDE] = std::array::from_fn(|i| recipe.side[i].as_deref());
        let stab = evaluate_stability(&side, recipe.required_stability, self.stabilizer_bonus);
        if stab.risk.is_blocked() {
            return Err(MultiblockError::CriticalInstability(stab));
        }
        let infusion = Infusion::new(recipe.essence_need);
        self.active = Some(ActiveJob {
            recipe,
            main_loaded: false,
            side_loaded: [false; MAX_SIDE],
            infusion,
        });
        self.phase = MultiblockPhase::Loading;
        Ok(stab)
    }

    /// 自动投入一件物品：优先中心底座，其次按序号填入首个匹配的副底座。
    pub fn feed_item(&mut self, item: &str) -> FeedResult {
        let Some(job) = self
            .active
            .as_mut()
            .filter(|_| self.phase == MultiblockPhase::Loading)
        else {
            return FeedResult::Rejected;
        };
        if !job.main_loaded && job.recipe.main_item == item {
            job.main_loaded = true;
            return FeedResult::Main;
        }
        for i in 0..MAX_SIDE {
            if !job.side_loaded[i] && job.recipe.side[i].as_deref() == Some(item) {
                job.side_loaded[i] = true;
                return FeedResult::Side(i + 1);
            }
        }
        FeedResult::Rejected
    }

    /// 从管道/库网供应中吸取所需谐质；返回是否已全部齐备。
    pub fn feed_essence(&mut self, supply: &mut Spectrum) -> bool {
        match self
            .active
            .as_mut()
            .filter(|_| self.phase == MultiblockPhase::Loading)
        {
            Some(job) => job.infusion.pull(supply),
            None => false,
        }
    }

    /// 主动取消当前投料或加工，已投入材料与已吸入谐质转入待回滚区。
    pub fn cancel(&mut self) -> Result<(), MultiblockError> {
        match self.phase {
            MultiblockPhase::Loading | MultiblockPhase::Processing { .. } => {
                self.abort_with(AbortReason::ManualCancel);
                Ok(())
            }
            _ => Err(MultiblockError::NotActive),
        }
    }

    /// 将摆料完成、到齐即出货的注谐交给现有供料站点。返回需求和唯一的注谐进度。
    ///
    /// 仅在尚未吸谐、已达稳定度要求且无稳定器、副产或后续加工时可交接。
    /// 失败保留原作业，仍可使用状态机的投料或回滚路径。
    pub fn handoff_instant_infusion(&mut self) -> Option<(Spectrum, Infusion)> {
        if self.phase != MultiblockPhase::Loading || self.stabilizer_bonus != 0 {
            return None;
        }
        let job = self.active.as_ref()?;
        if !job.items_loaded()
            || job.recipe.process_ms != 0
            || job.recipe.byproduct.is_some()
            || job.infusion.missing() != job.recipe.essence_need
            || !job.stability(self.stabilizer_bonus).ok()
        {
            return None;
        }
        let job = self.active.take()?;
        self.phase = MultiblockPhase::Idle;
        Some((job.recipe.essence_need, job.infusion))
    }

    /// 按游戏毫秒推进状态机；单次长步进与多次短步进结果一致。
    pub fn step(&mut self, dt_ms: u64) -> MultiblockPhase {
        match self.phase {
            MultiblockPhase::Loading => {
                if !self.active.as_ref().is_some_and(ActiveJob::all_ready) {
                    return self.phase;
                }
                if self.is_critically_unstable() {
                    self.abort_with(AbortReason::CriticalInstability);
                    return self.phase;
                }
                self.phase = MultiblockPhase::Processing { elapsed_ms: 0 };
                if dt_ms > 0 {
                    return self.advance_processing(0, dt_ms);
                }
                self.phase
            }
            MultiblockPhase::Processing { elapsed_ms } => {
                self.advance_processing(elapsed_ms, dt_ms)
            }
            _ => self.phase,
        }
    }

    /// 回收已完成批次的主产物与副产物并复位为空闲；重复调用返回空批次。
    pub fn collect_outputs(&mut self) -> OutputBatch {
        if self.phase != MultiblockPhase::Completed {
            return OutputBatch::default();
        }
        self.phase = MultiblockPhase::Idle;
        std::mem::take(&mut self.outputs)
    }

    /// 回收中止批次的退回材料与谐质并复位为空闲；重复调用返回空批次。
    pub fn collect_rollback(&mut self) -> RollbackBatch {
        if !matches!(self.phase, MultiblockPhase::Aborted { .. }) {
            return RollbackBatch::default();
        }
        self.phase = MultiblockPhase::Idle;
        std::mem::take(&mut self.rollback)
    }

    /// 生成只读状态快照供界面展示与联机同步。
    pub fn view(&self) -> MultiblockView {
        let (recipe_id, stability, total_ms, missing_essence) = match &self.active {
            Some(job) => (
                Some(job.recipe.id.clone()),
                Some(job.stability(self.stabilizer_bonus)),
                job.recipe.process_ms,
                job.infusion.missing(),
            ),
            None => (None, None, 0, Spectrum::default()),
        };
        let elapsed_ms = match self.phase {
            MultiblockPhase::Processing { elapsed_ms } => elapsed_ms,
            MultiblockPhase::Completed => total_ms,
            _ => 0,
        };
        MultiblockView {
            phase: self.phase,
            recipe_id,
            stability,
            elapsed_ms,
            total_ms,
            missing_essence,
            has_output: !self.outputs.is_empty(),
            has_rollback: !self.rollback.is_empty(),
        }
    }

    fn is_critically_unstable(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|j| j.stability(self.stabilizer_bonus).risk.is_blocked())
    }

    fn advance_processing(&mut self, elapsed_ms: u64, dt_ms: u64) -> MultiblockPhase {
        if self.is_critically_unstable() {
            self.abort_with(AbortReason::StabilityDropped);
            return self.phase;
        }
        let Some(job) = self.active.as_ref() else {
            return self.phase;
        };
        let next = elapsed_ms.saturating_add(dt_ms).min(job.recipe.process_ms);
        if next >= job.recipe.process_ms {
            let job = self.active.take().unwrap();
            let mut items = vec![(job.recipe.output_item, job.recipe.output_count)];
            items.extend(job.recipe.byproduct);
            self.outputs = OutputBatch { items };
            self.phase = MultiblockPhase::Completed;
        } else {
            self.phase = MultiblockPhase::Processing { elapsed_ms: next };
        }
        self.phase
    }

    fn abort_with(&mut self, reason: AbortReason) {
        if let Some(job) = self.active.take() {
            self.rollback = job.drain_rollback();
        }
        self.phase = MultiblockPhase::Aborted { reason };
    }
}
