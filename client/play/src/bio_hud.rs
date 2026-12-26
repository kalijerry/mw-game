//! 农牧生态进度与通关结算的只读快照汇总（供桌面 HUD 与结算浮层消费）。
//!
//! 本模块不新增跨包依赖，关闭 `farm`/`husbandry`/`factory` 等可选特性时同样可用。
//! 开启 `farm` 特性时提供从 `mw_mod_farm::FarmMilestone` 填充字段的辅助方法；
//! 里程碑判定规则仍以权威端 `mw-mod-farm::victory`、`mw-mod-culture`、`mw-mod-diet` 为准。

/// 农牧生态通关里程碑总数。
pub const BIO_MILESTONE_COUNT: u8 = 5;
/// 高阶杂交达成所需的最少三项性状之和（与 `mw-mod-farm::victory` 对齐）。
pub const BIO_HYBRID_TRAIT_SUM_MIN: u16 = 9;
/// 温室稳定运行所需的最少活跃种植槽数。
pub const BIO_MIN_GH_STABLE_SLOTS: usize = 1;
/// 功能蜂种育种达标所需的最少非野生蜂种数。
pub const BIO_MIN_FUNCTIONAL_BEES: usize = 1;
/// 多样性宴席烹饪达标所需的最少不同菜肴种数。
pub const BIO_MIN_FEAST_DISHES: usize = 4;

/// 农牧四域汇总的只读进度输入快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BioProgressInput {
    /// 田地与种子库中的最高三项性状之和。
    pub best_trait_sum: u16,
    /// 温室控制器档位。
    pub greenhouse_tier: u8,
    /// 温室当前活跃生长槽数。
    pub active_greenhouse_slots: usize,
    /// 温室水肥供给是否充足。
    pub greenhouse_has_supply: bool,
    /// 已培育的非野生功能蜂种数量。
    pub functional_bee_count: usize,
    /// 基因库已收录至少一个等位基因的关键位点数。
    pub bank_key_loci_covered: u32,
    /// 基因库关键位点总数。
    pub bank_key_loci_total: u32,
    /// 已烹调的不同菜肴数量。
    pub distinct_dishes_cooked: usize,
    /// 已烹调的不同后期菜肴数量。
    pub distinct_later_dishes_cooked: usize,
    /// 当前最高饮食多样性档位（`0..=3`）。
    pub variety_tier: u8,
    /// 是否存在四类营养均 ≥ 50 的玩家。
    pub nutrients_balanced: bool,
    /// 权威端锁存的五项里程碑状态（为空时按字段实时计算展示）。
    pub latched: Option<[bool; 5]>,
    /// 权威端是否已完成一次性通关结算。
    pub settled: bool,
    /// 首次通关结算的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
}

impl BioProgressInput {
    /// 使用 `mw_mod_farm::FarmMilestone` 填充农田与温室指标。
    #[cfg(feature = "farm")]
    pub fn with_farm_milestone(mut self, farm: &mw_mod_farm::FarmMilestone) -> Self {
        self.best_trait_sum = farm.best_trait_sum;
        self.greenhouse_tier = farm.greenhouse_tier;
        self.active_greenhouse_slots = farm.active_greenhouse_slots;
        self.greenhouse_has_supply = farm.greenhouse_has_supply;
        self
    }

    /// 依据当前输入计算五项里程碑布尔数组（顺序固定）。
    pub fn evaluate_flags(&self) -> [bool; 5] {
        [
            self.best_trait_sum >= BIO_HYBRID_TRAIT_SUM_MIN,
            self.greenhouse_tier >= 3
                && self.active_greenhouse_slots >= BIO_MIN_GH_STABLE_SLOTS
                && self.greenhouse_has_supply,
            self.functional_bee_count >= BIO_MIN_FUNCTIONAL_BEES,
            self.bank_key_loci_total > 0 && self.bank_key_loci_covered >= self.bank_key_loci_total,
            self.distinct_dishes_cooked >= BIO_MIN_FEAST_DISHES
                && self.distinct_later_dishes_cooked >= 1,
        ]
    }
}

/// 首次农牧生态通关弹窗所需的汇总数据。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BioVictorySummary {
    /// 首次通关结算的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
    /// 达成里程碑数。
    pub completed_count: u8,
    /// 最高三项性状之和。
    pub best_trait_sum: u16,
    /// 基因库已收录关键位点数。
    pub bank_key_loci_covered: u32,
    /// 基因库关键位点总数。
    pub bank_key_loci_total: u32,
    /// 已烹调不同菜肴数。
    pub distinct_dishes_cooked: usize,
    /// 已烹调不同后期菜肴数。
    pub distinct_later_dishes_cooked: usize,
}

/// 客户端持有的只读农牧生态 HUD 与一次性通关弹窗状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BioHudState {
    /// 最近一次同步的农牧进度输入。
    pub progress: BioProgressInput,
    /// 五项已锁存里程碑。
    pub latched: [bool; 5],
    /// 权威端是否已完成通关结算。
    pub settled: bool,
    /// 首次通关结算的游戏毫秒时刻。
    pub settled_at_ms: Option<u64>,
    /// 本存档是否已弹出过农牧通关结算浮层（防止重复弹窗）。
    pub victory_shown: bool,
    /// 是否已收到至少一份农牧进度快照。
    pub synced: bool,
}

impl BioHudState {
    /// 应用一份只读农牧进度快照；若首次观察到 `settled == true` 且尚未展示弹窗，返回 `true`。
    pub fn apply_snapshot(&mut self, input: BioProgressInput) -> bool {
        let flags = input.latched.unwrap_or_else(|| input.evaluate_flags());
        for (slot, met) in self.latched.iter_mut().zip(flags) {
            *slot |= met;
        }
        self.settled |= input.settled;
        if input.settled_at_ms.is_some() {
            self.settled_at_ms = input.settled_at_ms;
        }
        self.progress = input;
        self.synced = true;
        self.should_show_victory_popup()
    }

    /// 是否已同步到可供渲染的农牧进度。
    pub fn active(&self) -> bool {
        self.synced
    }

    /// 返回已达成并锁存的里程碑项数（`0..=5`）。
    pub fn completed_count(&self) -> u8 {
        self.latched.into_iter().filter(|&b| b).count() as u8
    }

    /// 返回五项里程碑是否全部达成。
    pub fn all_met(&self) -> bool {
        self.completed_count() == BIO_MILESTONE_COUNT
    }

    /// 是否应在当前帧首次弹出农牧通关结算浮层。
    pub fn should_show_victory_popup(&self) -> bool {
        self.settled && !self.victory_shown
    }

    /// 标记本次通关结算浮层已弹出或已被用户关闭。
    pub fn mark_victory_shown(&mut self) {
        self.victory_shown = true;
    }

    /// 从本地存档标志预置 `victory_shown`（避免重开存档重复弹窗）。
    pub fn seed_victory_shown(&mut self, shown: bool) {
        self.victory_shown |= shown;
    }

    /// 取出一次待弹出的农牧通关结算摘要并置位 `victory_shown`；已弹过或未通关返回 `None`。
    pub fn take_victory_popup(&mut self) -> Option<BioVictorySummary> {
        if !self.should_show_victory_popup() {
            return None;
        }
        self.victory_shown = true;
        Some(BioVictorySummary {
            settled_at_ms: self.settled_at_ms,
            completed_count: self.completed_count(),
            best_trait_sum: self.progress.best_trait_sum,
            bank_key_loci_covered: self.progress.bank_key_loci_covered,
            bank_key_loci_total: self.progress.bank_key_loci_total,
            distinct_dishes_cooked: self.progress.distinct_dishes_cooked,
            distinct_later_dishes_cooked: self.progress.distinct_later_dishes_cooked,
        })
    }
}

impl crate::game::VoxelGame {
    /// 只读访问农牧生态 HUD 状态。
    pub fn bio_hud(&self) -> &BioHudState {
        &self.bio
    }

    /// 可变访问农牧生态 HUD 状态（供宿主同步通关弹窗标记）。
    pub fn bio_hud_mut(&mut self) -> &mut BioHudState {
        &mut self.bio
    }

    /// 标记农牧通关结算已展示，避免重复弹出。
    pub fn mark_bio_victory_shown(&mut self) {
        self.bio.mark_victory_shown();
    }

    /// 从存档标志预置农牧 `victory_shown`。
    pub fn seed_bio_victory_shown(&mut self, shown: bool) {
        self.bio.seed_victory_shown(shown);
    }

    /// 取出首次农牧通关结算摘要并置位 `victory_shown`。
    pub fn take_bio_victory_popup(&mut self) -> Option<BioVictorySummary> {
        self.bio.take_victory_popup()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done_input() -> BioProgressInput {
        BioProgressInput {
            best_trait_sum: 9,
            greenhouse_tier: 3,
            active_greenhouse_slots: 1,
            greenhouse_has_supply: true,
            functional_bee_count: 1,
            bank_key_loci_covered: 4,
            bank_key_loci_total: 4,
            distinct_dishes_cooked: 4,
            distinct_later_dishes_cooked: 1,
            variety_tier: 2,
            nutrients_balanced: true,
            latched: None,
            settled: true,
            settled_at_ms: Some(90_000),
        }
    }

    #[test]
    fn bio_popup_fires_once_and_latches_milestones() {
        let mut st = BioHudState::default();
        assert!(!st.active());
        let partial = BioProgressInput {
            best_trait_sum: 9,
            ..Default::default()
        };
        assert!(!st.apply_snapshot(partial));
        assert!(st.active());
        assert_eq!(st.completed_count(), 1);
        assert!(st.latched[0]);

        // 即使后续输入性状下降，已锁存项不回退。
        assert!(!st.apply_snapshot(BioProgressInput::default()));
        assert_eq!(st.completed_count(), 1);

        assert!(st.apply_snapshot(done_input()));
        assert!(st.all_met());
        let popup = st.take_victory_popup().expect("first popup");
        assert_eq!(popup.settled_at_ms, Some(90_000));
        assert_eq!(popup.completed_count, 5);
        assert!(st.take_victory_popup().is_none());
        assert!(!st.apply_snapshot(done_input()));
    }

    #[test]
    fn seeded_bio_victory_suppresses_reopen_popup() {
        let mut st = BioHudState::default();
        st.seed_victory_shown(true);
        assert!(!st.apply_snapshot(done_input()));
        assert!(st.take_victory_popup().is_none());
        assert!(st.settled);
    }
}
