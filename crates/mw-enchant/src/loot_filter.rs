//! 掉落物与装备自动分拣纯规则：按类别、稀有度、词条数与耐久阈值判定保留/销毁/拆解。

/// 掉落物或背包物品的分拣类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LootCategory {
    /// 采掘/施工工具。
    Tool,
    /// 近战/远程武器。
    Weapon,
    /// 护甲装备。
    Armor,
    /// 铭文卷轴。
    Scroll,
    /// 基础或进阶材料。
    Material,
    /// 无价值杂物。
    Junk,
}

impl LootCategory {
    /// 是否属于可拆解装备类别（工具、武器、护甲）。
    pub const fn is_equipment(self) -> bool {
        matches!(self, Self::Tool | Self::Weapon | Self::Armor)
    }
}

/// 物品稀有度阶位（枚举顺序即从低到高的比较顺序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rarity {
    /// 普通。
    Common = 0,
    /// 精良。
    Uncommon = 1,
    /// 稀有。
    Rare = 2,
    /// 史诗。
    Epic = 3,
    /// 遗物。
    Relic = 4,
}

impl Rarity {
    /// 固定枚举顺序表。
    pub const ALL: [Rarity; 5] = [
        Self::Common,
        Self::Uncommon,
        Self::Rare,
        Self::Epic,
        Self::Relic,
    ];

    /// 稀有度对应的基础回收精华点数（普通 2，递增至遗物 32）。
    pub const fn base_essence(self) -> u64 {
        match self {
            Self::Common => 2,
            Self::Uncommon => 4,
            Self::Rare => 8,
            Self::Epic => 16,
            Self::Relic => 32,
        }
    }
}

/// 分拣动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SortAction {
    /// 保留在背包或目标箱体。
    Keep,
    /// 销毁（丢弃杂物或无回收价值物品）。
    Destroy,
    /// 送入拆解回收队列。
    Salvage,
}

/// 参与分拣判定的物品摘要信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LootCandidate {
    /// 物品类别。
    pub category: LootCategory,
    /// 物品稀有度。
    pub rarity: Rarity,
    /// 常规词条数量。
    pub enchant_count: u8,
    /// 当前剩余耐久千分比（`0..=1000`）；无耐久物品为 `None`。
    pub durability_permille: Option<u16>,
    /// 堆叠数量。
    pub count: u32,
    /// 是否被玩家手动锁定（锁定时强制 [`SortAction::Keep`]）。
    pub locked: bool,
}

/// 单条自动分拣规则；所有 `Some` 字段均须同时满足才命中。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterRule {
    /// 限定类别；`None` 表示匹配任意类别。
    pub category: Option<LootCategory>,
    /// 稀有度下限（含）。
    pub min_rarity: Option<Rarity>,
    /// 稀有度上限（含）。
    pub max_rarity: Option<Rarity>,
    /// 常规词条数量下限（含）。
    pub min_enchants: Option<u8>,
    /// 常规词条数量上限（含）。
    pub max_enchants: Option<u8>,
    /// 剩余耐久千分比下限（含）；设置时无耐久物品不命中。
    pub min_durability_permille: Option<u16>,
    /// 剩余耐久千分比上限（含）；设置时无耐久物品不命中。
    pub max_durability_permille: Option<u16>,
    /// 命中后执行的分拣动作。
    pub action: SortAction,
}

impl FilterRule {
    /// 判断给定物品是否满足本条规则的全部约束。
    pub fn matches(&self, item: &LootCandidate) -> bool {
        if let Some(cat) = self.category {
            if item.category != cat {
                return false;
            }
        }
        if let Some(min_r) = self.min_rarity {
            if item.rarity < min_r {
                return false;
            }
        }
        if let Some(max_r) = self.max_rarity {
            if item.rarity > max_r {
                return false;
            }
        }
        if let Some(min_e) = self.min_enchants {
            if item.enchant_count < min_e {
                return false;
            }
        }
        if let Some(max_e) = self.max_enchants {
            if item.enchant_count > max_e {
                return false;
            }
        }
        if let Some(min_d) = self.min_durability_permille {
            match item.durability_permille {
                Some(d) if d.min(1000) >= min_d => {}
                _ => return false,
            }
        }
        if let Some(max_d) = self.max_durability_permille {
            match item.durability_permille {
                Some(d) if d.min(1000) <= max_d => {}
                _ => return false,
            }
        }
        true
    }
}

/// 有序分拣策略（按顺序匹配第一条命中规则）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LootFilterPolicy {
    /// 是否强制保护已手动锁定的物品。
    pub protect_locked: bool,
    /// 按优先级排列的规则列表。
    pub rules: Vec<FilterRule>,
    /// 未命中任何规则时的默认动作。
    pub default_action: SortAction,
}

impl LootFilterPolicy {
    /// 均衡默认策略：
    /// - 杂物销毁；
    /// - 无词条的普通/精良工具、武器、护甲送拆解；
    /// - 耐久低于 200‰ 的普通/精良装备送拆解；
    /// - 其余保留。
    pub fn balanced_default() -> Self {
        let base_salvage = FilterRule {
            category: None,
            min_rarity: None,
            max_rarity: Some(Rarity::Uncommon),
            min_enchants: None,
            max_enchants: Some(0),
            min_durability_permille: None,
            max_durability_permille: None,
            action: SortAction::Salvage,
        };
        let worn_salvage = FilterRule {
            category: None,
            min_rarity: None,
            max_rarity: Some(Rarity::Uncommon),
            min_enchants: None,
            max_enchants: None,
            min_durability_permille: None,
            max_durability_permille: Some(200),
            action: SortAction::Salvage,
        };
        Self {
            protect_locked: true,
            rules: vec![
                FilterRule {
                    category: Some(LootCategory::Junk),
                    min_rarity: None,
                    max_rarity: Some(Rarity::Common),
                    min_enchants: None,
                    max_enchants: None,
                    min_durability_permille: None,
                    max_durability_permille: None,
                    action: SortAction::Destroy,
                },
                FilterRule {
                    category: Some(LootCategory::Tool),
                    ..base_salvage
                },
                FilterRule {
                    category: Some(LootCategory::Weapon),
                    ..base_salvage
                },
                FilterRule {
                    category: Some(LootCategory::Armor),
                    ..base_salvage
                },
                FilterRule {
                    category: Some(LootCategory::Tool),
                    ..worn_salvage
                },
                FilterRule {
                    category: Some(LootCategory::Weapon),
                    ..worn_salvage
                },
                FilterRule {
                    category: Some(LootCategory::Armor),
                    ..worn_salvage
                },
            ],
            default_action: SortAction::Keep,
        }
    }
}

/// 批量分拣结果（保存输入切片下标，避免复制大对象）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootPartition {
    /// 判定为保留的物品下标。
    pub keep: Vec<usize>,
    /// 判定为送拆解的物品下标。
    pub salvage: Vec<usize>,
    /// 判定为销毁的物品下标。
    pub destroy: Vec<usize>,
}

/// 按策略对单件物品判定分拣动作。
pub fn classify_loot(policy: &LootFilterPolicy, item: &LootCandidate) -> SortAction {
    if policy.protect_locked && item.locked {
        return SortAction::Keep;
    }
    for rule in &policy.rules {
        if rule.matches(item) {
            return rule.action;
        }
    }
    policy.default_action
}

/// 批量分拣物品列表，返回三个互不重叠且覆盖全部输入的下标集合。
pub fn partition_loot(policy: &LootFilterPolicy, items: &[LootCandidate]) -> LootPartition {
    let mut out = LootPartition::default();
    for (idx, item) in items.iter().enumerate() {
        match classify_loot(policy, item) {
            SortAction::Keep => out.keep.push(idx),
            SortAction::Salvage => out.salvage.push(idx),
            SortAction::Destroy => out.destroy.push(idx),
        }
    }
    out
}
