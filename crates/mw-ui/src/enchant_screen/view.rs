//! 铭刻附魔专属三页签界面的纯数据视图与动作枚举（严守 `mw-ui` 白名单，零玩法/图形依赖）。

/// 铭刻附魔工艺界面的三个页签。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EnchantTab {
    /// 铭刻台：环境共鸣阵 + 3 路线候选铭刻 + 候选池重调。
    #[default]
    Inscribe,
    /// 重铸融合台：拓印成卷 / 同级升阶 / 跨装备转移。
    Reforge,
    /// 祛魔解刻台：净洗返还 / 净化禁忌刻痕 / 抽印成卷。
    Cleanse,
}

impl EnchantTab {
    /// 按页签栏固定顺序返回全部三个页签。
    pub const ALL: [EnchantTab; 3] = [Self::Inscribe, Self::Reforge, Self::Cleanse];

    /// 页签下标（0..3）。
    pub const fn index(self) -> usize {
        match self {
            Self::Inscribe => 0,
            Self::Reforge => 1,
            Self::Cleanse => 2,
        }
    }

    /// 对应的本地化标题键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Inscribe => "ui.enchant.tab.inscribe",
            Self::Reforge => "ui.enchant.tab.reforge",
            Self::Cleanse => "ui.enchant.tab.cleanse",
        }
    }
}

/// 重铸融合台的四项子操作模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReforgeMode {
    /// 印模拓印（`imprints_used < 2`）。
    #[default]
    Imprint,
    /// 同级升阶（`L + L -> L + 1`）。
    Upgrade,
    /// 跨装备/卷轴转移。
    Transfer,
    /// 词条重铸池与锁定预览。
    Pool,
}

impl ReforgeMode {
    /// 全部子模式固定顺序。
    pub const ALL: [ReforgeMode; 4] = [Self::Imprint, Self::Upgrade, Self::Transfer, Self::Pool];

    /// 模式下标（0..4）。
    pub const fn index(self) -> usize {
        match self {
            Self::Imprint => 0,
            Self::Upgrade => 1,
            Self::Transfer => 2,
            Self::Pool => 3,
        }
    }

    /// 本地化标签键。
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Imprint => "ui.enchant.reforge.imprint",
            Self::Upgrade => "ui.enchant.reforge.upgrade",
            Self::Transfer => "ui.enchant.reforge.transfer",
            Self::Pool => "ui.enchant.reforge.pool",
        }
    }
}

/// 单个共鸣谱系的千分比占比与能量。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineageShare {
    /// 稳定谱系标识（`archive`/`crystal`/`hearth`/`sylvan`/`signal`/`abyssal`）。
    pub id: String,
    /// 本地化显示名。
    pub label: String,
    /// 千分比权重（0..=1000）。
    pub permille: u32,
    /// 谱系能量值。
    pub power: u32,
}

/// 单种环境触媒方块的共鸣统计明细（悬停提示用）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalystView {
    /// 方块显示名或基名。
    pub name: String,
    /// 所属谱系名。
    pub lineage_label: String,
    /// 计入数量（受 `cap` 封顶）。
    pub counted: u32,
    /// 周围原始数量。
    pub raw_count: u32,
    /// 同类计入上限（通常为 4）。
    pub cap: u32,
    /// 贡献能量。
    pub power: u32,
}

/// 环境共鸣阵仪表盘只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResonanceView {
    /// 总共鸣能量 `P`。
    pub total_power: u32,
    /// 当前共鸣阶位（1 / 2 / 3）。
    pub tier: u8,
    /// 是否解锁禁忌冒险路线。
    pub forbidden_unlocked: bool,
    /// 6 大谱系倾向分布。
    pub lineages: Vec<LineageShare>,
    /// 周围触媒方块统计明细。
    pub catalysts: Vec<CatalystView>,
}

impl Default for ResonanceView {
    fn default() -> Self {
        Self {
            total_power: 0,
            tier: 1,
            forbidden_unlocked: false,
            lineages: Vec::new(),
            catalysts: Vec::new(),
        }
    }
}

/// 单条铭刻词条展示项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffixView {
    /// 稳定词条 ID。
    pub id: String,
    /// 本地化词条名。
    pub name: String,
    /// 词条等级（1 起）。
    pub level: u8,
    /// 最高等级。
    pub max_level: u8,
    /// 是否为双刃禁忌刻痕。
    pub is_curse: bool,
    /// 可联动或已触发的共鸣标签。
    pub synergy_tags: Vec<String>,
}

/// 铭刻台单条路线候选卡视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferCardView {
    /// 路线下标（0 稳健 / 1 专精 / 2 禁忌冒险）。
    pub route_index: u8,
    /// 路线标题。
    pub title: String,
    /// 所需历练点数。
    pub xp_cost: u64,
    /// 所需主谱系触媒显示名。
    pub catalyst_name: String,
    /// 所需触媒数量。
    pub catalyst_count: u32,
    /// 玩家当前持有的对应触媒数量。
    pub catalyst_have: u32,
    /// 候选词条列表。
    pub affixes: Vec<AffixView>,
    /// 是否包含双刃禁忌刻痕。
    pub has_curse: bool,
    /// 禁忌刻痕醒目风险说明。
    pub curse_warning: Option<String>,
    /// 不可执行原因（如未解锁禁忌路线、装备不可铭刻或材料不足）。
    pub locked_reason: Option<String>,
    /// 当前是否可直接执行铭刻。
    pub affordable: bool,
}

/// 重铸融合台实时预览视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReforgePreviewView {
    /// 当前子模式。
    pub mode: ReforgeMode,
    /// 所需历练点数。
    pub xp_cost: u64,
    /// 额外材料消耗描述（如 `"石英 ×1"`）。
    pub extra_cost: String,
    /// 预览成品词条差异或列表。
    pub result_affixes: Vec<AffixView>,
    /// 是否可执行。
    pub can_apply: bool,
    /// 不可执行时的清晰原因提示。
    pub reject_reason: Option<String>,
}

/// 祛魔解刻台单条词条操作预览项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanseEntryView {
    /// 词条基本信息。
    pub affix: AffixView,
    /// 净洗返还历练（禁忌刻痕为 0）。
    pub cleanse_xp_refund: u64,
    /// 净化费用（常规为 0，禁忌刻痕为 15）。
    pub cleanse_xp_cost: u64,
    /// 抽印成卷历练费用。
    pub extract_xp_cost: u64,
    /// 当前是否可执行净洗/净化。
    pub can_cleanse: bool,
    /// 净洗不可执行原因。
    pub cleanse_reason: Option<String>,
    /// 当前是否可执行抽印成卷。
    pub can_extract: bool,
    /// 抽印不可执行原因。
    pub extract_reason: Option<String>,
}

/// 铭刻附魔三页签完整只读视图模型（由桌面端组装并每帧/每次提交后同步）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnchantView {
    /// 当前活动页签与设施标题。
    pub tab: EnchantTab,
    pub station_title: String,
    /// 玩家历练余额与成长等级。
    pub player_xp: u64,
    pub display_level: u32,
    /// 重调所需历练、材料文案与可执行状态。
    pub retune_xp: u64,
    pub retune_catalyst: String,
    pub can_retune: bool,
    /// 主/副装备槽绑定的主背包格号。
    pub target_slot: Option<usize>,
    pub secondary_slot: Option<usize>,
    /// 主/副装备当前词条与主装备拓印计数。
    pub target_affixes: Vec<AffixView>,
    pub secondary_affixes: Vec<AffixView>,
    pub target_imprints: u8,
    pub max_imprints: u8,
    /// 共鸣阵与 3 路线候选卡片。
    pub resonance: ResonanceView,
    pub offers: Vec<OfferCardView>,
    /// 重铸融合子模式、选中词条与融合预览。
    pub reforge_mode: ReforgeMode,
    pub selected_affix: Option<String>,
    pub reforge_preview: Option<ReforgePreviewView>,
    /// 重铸池模式下的已锁定词条 ID 列表与候选池预览。
    pub locked_affixes: Vec<String>,
    pub reforge_pool_preview: Option<super::pool_view::ReforgePoolPreviewView>,
    /// 祛魔解刻词条明细与最近一次操作结果提示。
    pub cleanse_entries: Vec<CleanseEntryView>,
    pub feedback: Option<(bool, String)>,
}

/// 铭刻附魔界面发给宿主的纯动作请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnchantCmd {
    /// 切换页签。
    SwitchTab(EnchantTab),
    /// 绑定或清空主装备槽（主背包格号）。
    SelectTarget(Option<usize>),
    /// 绑定或清空副装备/卷轴槽（主背包格号）。
    SelectSecondary(Option<usize>),
    /// 铭刻台执行指定路线铭刻。
    Inscribe { slot: u16, route_index: u8 },
    /// 铭刻台重调候选池。
    Retune,
    /// 切换重铸融合子模式。
    SetReforgeMode(ReforgeMode),
    /// 选中某条词条（融合或祛魔）。
    SelectAffix(String),
    /// 切换重铸池模式下的锁定词条。
    ToggleReforgeLock(String),
    /// 执行重铸融合操作（拓印/升阶/转移）。
    ApplyReforge {
        mode: ReforgeMode,
        dst_slot: u16,
        src_slot: u16,
        entry_id: String,
    },
    /// 祛魔台净洗或净化指定词条。
    Cleanse { slot: u16, entry_id: String },
    /// 祛魔台抽印指定词条为铭文卷轴。
    Extract { slot: u16, entry_id: String },
}
