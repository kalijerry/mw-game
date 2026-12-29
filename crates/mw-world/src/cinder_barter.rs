//! 炽隙维度以物易物部落交易、金甲中立与干涸浮翼块补水孵化的纯底座规则。
//!
//! 所有随机抽取均由显式 `(seed, roll_index)` 驱动，不依赖线程、墙钟或全局随机源；
//! 浮翼块孵化按游戏刻总数确定性推进，与单步分片大小无关。

/// 干涸浮翼块单个孵化阶段所需游戏刻数（20 tick/s 下为 200 秒）。
pub const FLOATWING_STAGE_DURATION_TICKS: u64 = 4_000;
/// 干涸浮翼块从干涸到孵化完成共需阶段数。
pub const FLOATWING_HATCH_STAGES: u64 = 3;
/// 干涸浮翼块完成孵化所需的累计总游戏刻数。
pub const FLOATWING_TOTAL_HATCH_TICKS: u64 =
    FLOATWING_STAGE_DURATION_TICKS * FLOATWING_HATCH_STAGES;

/// 实体四个护甲槽是否装备金质护甲的快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ArmorSlots {
    /// 头盔是否为金质护甲。
    pub head_gold: bool,
    /// 胸甲是否为金质护甲。
    pub chest_gold: bool,
    /// 护腿是否为金质护甲。
    pub legs_gold: bool,
    /// 靴子是否为金质护甲。
    pub feet_gold: bool,
}

impl ArmorSlots {
    /// 至少穿戴任意一件金质护甲时返回 `true`。
    pub const fn any_gold(self) -> bool {
        self.head_gold || self.chest_gold || self.legs_gold || self.feet_gold
    }
}

/// 判定以物易物部落对玩家是否保持中立。
///
/// 穿戴任意金质护甲且未激怒部落时不主动敌对；若玩家主动攻击或偷窃开箱触发激怒则敌对。
pub const fn is_barter_clan_neutral(armor: ArmorSlots, provoked_by_player: bool) -> bool {
    !provoked_by_player && armor.any_gold()
}

/// 以物易物投金锭可兑换的物品种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarterItem {
    /// 跃迁珍珠。
    WarpPearl,
    /// 防火药剂。
    FireResistPotion,
    /// 裂隙石。
    RiftStone,
    /// 弦砂。
    ChordSand,
    /// 铁粒。
    IronNugget,
    /// 线。
    Thread,
    /// 石英碎片。
    QuartzShard,
    /// 黑曜石。
    ObsidianBlock,
}

/// 以物易物兑换表条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarterEntry {
    /// 兑换所得物品。
    pub item: BarterItem,
    /// 抽取权重（相对总权重）。
    pub weight: u32,
    /// 单次兑换最少数量。
    pub min_count: u16,
    /// 单次兑换最多数量（含）。
    pub max_count: u16,
}

/// 默认金锭以物易物兑换表（总权重 120）。
pub const BARTER_TABLE: &[BarterEntry] = &[
    BarterEntry {
        item: BarterItem::WarpPearl,
        weight: 12,
        min_count: 2,
        max_count: 4,
    },
    BarterEntry {
        item: BarterItem::FireResistPotion,
        weight: 8,
        min_count: 1,
        max_count: 1,
    },
    BarterEntry {
        item: BarterItem::RiftStone,
        weight: 20,
        min_count: 4,
        max_count: 10,
    },
    BarterEntry {
        item: BarterItem::ChordSand,
        weight: 20,
        min_count: 2,
        max_count: 8,
    },
    BarterEntry {
        item: BarterItem::IronNugget,
        weight: 20,
        min_count: 10,
        max_count: 24,
    },
    BarterEntry {
        item: BarterItem::Thread,
        weight: 16,
        min_count: 3,
        max_count: 9,
    },
    BarterEntry {
        item: BarterItem::QuartzShard,
        weight: 14,
        min_count: 5,
        max_count: 12,
    },
    BarterEntry {
        item: BarterItem::ObsidianBlock,
        weight: 10,
        min_count: 1,
        max_count: 2,
    },
];

/// 单次以物易物抽取结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarterReward {
    /// 所得物品。
    pub item: BarterItem,
    /// 所得数量。
    pub count: u16,
}

/// 计算兑换表总权重。
pub fn barter_total_weight(table: &[BarterEntry]) -> u64 {
    table.iter().map(|entry| u64::from(entry.weight)).sum()
}

/// 使用默认 [`BARTER_TABLE`] 按 `(seed, roll_index)` 确定性抽取一次交易奖励。
pub fn draw_barter_reward(seed: u64, roll_index: u64) -> BarterReward {
    draw_from_table(BARTER_TABLE, seed, roll_index).expect("BARTER_TABLE must be non-empty")
}

/// 从给定兑换表按 `(seed, roll_index)` 确定性抽取一次交易奖励。
///
/// 当表为空或总权重为 0 时返回 `None`。
pub fn draw_from_table(table: &[BarterEntry], seed: u64, roll_index: u64) -> Option<BarterReward> {
    let total = barter_total_weight(table);
    if total == 0 {
        return None;
    }
    let pick = mix_u64(seed, roll_index) % total;
    let count_rng = mix_u64(seed ^ 0x9E37_79B9_7F4A_7C15, roll_index);

    let mut acc = 0u64;
    for entry in table {
        let w = u64::from(entry.weight);
        if w == 0 {
            continue;
        }
        acc += w;
        if pick < acc {
            let lo = entry.min_count.min(entry.max_count);
            let hi = entry.min_count.max(entry.max_count);
            let span = u64::from(hi - lo) + 1;
            let count = lo + (count_rng % span) as u16;
            return Some(BarterReward {
                item: entry.item,
                count,
            });
        }
    }
    None
}

#[inline]
fn mix_u64(seed: u64, index: u64) -> u64 {
    let mut z = seed.wrapping_add(index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 干涸浮翼块的补水孵化阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FloatwingStage {
    /// 干涸态（第 0 阶段）。
    Dry,
    /// 吸水润湿态（第 1 阶段）。
    Damp,
    /// 裂壳将孵态（第 2 阶段）。
    Cracking,
    /// 孵化完成，生成浮翼幼体（第 3 阶段）。
    Hatched,
}

/// 单次推进浮翼块孵化状态后的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloatwingStepOutcome {
    /// 正在补水或脱水推进，阶段未变化。
    Unchanged,
    /// 阶段发生跃迁（含补水升级或脱水退回）。
    StageChanged {
        /// 变化前阶段。
        from: FloatwingStage,
        /// 变化后阶段。
        to: FloatwingStage,
    },
    /// 本步刚刚完成孵化。
    Hatched,
    /// 之前已完成孵化，不再变化。
    AlreadyHatched,
}

/// 干涸浮翼块补水孵化状态机。
///
/// 内部仅保存累计游戏刻 `total_ticks`（`0..=FLOATWING_TOTAL_HATCH_TICKS`），
/// 保证按任意游戏刻切片推进都能得到完全一致的阶段与进度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FloatwingHatchState {
    total_ticks: u64,
}

impl FloatwingHatchState {
    /// 创建处于干涸初始态的浮翼块状态。
    pub const fn new() -> Self {
        Self { total_ticks: 0 }
    }

    /// 返回当前累计孵化游戏刻。
    pub const fn total_ticks(self) -> u64 {
        self.total_ticks
    }

    /// 返回当前孵化阶段。
    pub const fn stage(self) -> FloatwingStage {
        if self.total_ticks >= FLOATWING_TOTAL_HATCH_TICKS {
            FloatwingStage::Hatched
        } else if self.total_ticks >= FLOATWING_STAGE_DURATION_TICKS * 2 {
            FloatwingStage::Cracking
        } else if self.total_ticks >= FLOATWING_STAGE_DURATION_TICKS {
            FloatwingStage::Damp
        } else {
            FloatwingStage::Dry
        }
    }

    /// 按游戏刻推进补水孵化或脱水回退。
    pub fn step(&mut self, waterlogged: bool, delta_ticks: u64) -> FloatwingStepOutcome {
        let prev = self.stage();
        if prev == FloatwingStage::Hatched {
            return FloatwingStepOutcome::AlreadyHatched;
        }
        if waterlogged {
            self.total_ticks = self
                .total_ticks
                .saturating_add(delta_ticks)
                .min(FLOATWING_TOTAL_HATCH_TICKS);
        } else {
            self.total_ticks = self.total_ticks.saturating_sub(delta_ticks);
        }
        let next = self.stage();
        if next == FloatwingStage::Hatched {
            FloatwingStepOutcome::Hatched
        } else if next != prev {
            FloatwingStepOutcome::StageChanged {
                from: prev,
                to: next,
            }
        } else {
            FloatwingStepOutcome::Unchanged
        }
    }
}
