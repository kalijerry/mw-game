//! 魔法宿主的暂定数值，集中在这里，全部待平衡。

/// 一座存储终端最多装的元件数（暂定，待平衡）。
pub const MAX_CELLS: usize = 8;

/// 端口与终端连线的最远距离（格，暂定，待平衡）。
pub const LINK_RANGE: i32 = 64;

/// 谐镜配对、同频谐罐成组的最远距离（格，每轴）。
pub const PAIR_RANGE: i32 = 32;
/// 每面谐镜每整秒最多过的谐质。
pub const MIRROR_PER_S: u32 = 10;
/// 一组同频谐罐最多几个。
pub const LINKED_GROUP: usize = 4;
/// 一组同频谐罐共用的总容量（谐）。
pub const LINKED_CAP: u32 = 256;

/// 转换口、导入口、导出口、供给口各自的罐侧缓冲总容量（谐，暂定，待平衡）。
pub const PORT_BUFFER: u32 = 1_000;

/// 一级注谐台自带的谐罐容量（暂定，待平衡）：取普通谐罐容量。
pub const TABLE_TANK_T1: u32 = mw_magic::magic_infusion_interface::TANK_CAP_NORMAL;
/// 二级注谐台自带的谐罐容量（暂定，待平衡）：取加固谐罐容量，对应“口加管道”的更大缓冲。
pub const TABLE_TANK_T2: u32 = mw_magic::magic_infusion_interface::TANK_CAP_REINFORCED;

/// 每座祭台至多暂存的供奉物种类数（暂定，待平衡）。
pub const MAX_OFFERING_KINDS: usize = 16;

/// 析谐炉排队原料上限（件，暂定，待平衡）。
pub const FURNACE_INPUT_CAP: u32 = 64;

/// 蒸馏器自带的药草容量（束，暂定，待平衡）。
pub const DISTILL_HERB_CAP: u32 = 16;
/// 蒸馏器自带的水箱容量（毫升，暂定，待平衡）。
pub const DISTILL_WATER_CAP_ML: u32 = 2000;

/// 研究台一台最多登记的样本数（暂定，待平衡）。
pub const MAX_SAMPLES: usize = 256;

/// 研究项所需的样本谐谱合计（暂定，待平衡；设计只写“列出缺哪些谐质”，没给数值，按层级递增自定）：（研究项，（谐质，数量）…）。
/// 样本总和不低于需求才可解锁；条目与分片 `magic-essence-research-1` 的研究项一一对应。
pub const RESEARCH_NEEDS: &[(&str, &[(&str, u32)])] = &[
    ("base:research_essence_basic", &[("rigid", 4), ("flow", 4)]),
    (
        "base:research_infusion_basic",
        &[("rigid", 10), ("flow", 6)],
    ),
    ("base:research_field_basic", &[("rigid", 8), ("heat", 4)]),
    ("base:research_network_link", &[("flow", 12), ("tough", 4)]),
    (
        "base:research_automation_arm",
        &[("rigid", 16), ("cast", 6)],
    ),
    ("base:research_node_craft", &[("tough", 12), ("cast", 8)]),
    ("base:research_life_altar", &[("decay", 10), ("flow", 10)]),
    (
        "base:research_ritual_basic",
        &[("heat", 10), ("rigid", 10), ("flow", 10)],
    ),
    ("base:research_alloy", &[("tough", 20), ("cast", 10)]),
    ("base:research_area_adv", &[("rigid", 24), ("flow", 24)]),
    ("base:research_augment", &[("cast", 30), ("tough", 20)]),
    (
        "base:research_corrupt_alloy",
        &[("rust", 20), ("tough", 20)],
    ),
    ("base:research_craft_auto", &[("rigid", 30), ("flow", 20)]),
    ("base:research_distill", &[("heat", 20), ("flow", 16)]),
    (
        "base:research_essence_transport",
        &[("flow", 30), ("rigid", 12)],
    ),
    ("base:research_field_tune", &[("flow", 24), ("heat", 16)]),
    ("base:research_harmony_wood", &[("decay", 16), ("flow", 16)]),
    ("base:research_lattice", &[("rigid", 30), ("tough", 20)]),
    ("base:research_merge_equip", &[("cast", 24), ("rigid", 24)]),
    ("base:research_overcharge", &[("heat", 30), ("cast", 20)]),
    ("base:research_remote_ops", &[("flow", 40), ("cast", 20)]),
    ("base:research_replicate", &[("cast", 40), ("flow", 30)]),
    ("base:research_sigil", &[("flow", 30), ("cast", 20)]),
    ("base:research_small_gen", &[("heat", 24), ("rigid", 16)]),
    ("base:research_tool_adv", &[("rigid", 24), ("tough", 16)]),
    ("base:research_wand_craft", &[("rigid", 20), ("cast", 20)]),
    ("base:research_weaving", &[("silt", 16), ("flow", 16)]),
];

/// 缓转台配方（原方块，新方块）（暂定，待平衡；设计只举了泥土转草地）。
pub const TRANSMUTE_RECIPES: &[(&str, &str)] = &[("base:dirt", "base:grass")];
/// 缓转台最多欠着的周期数（暂定，待平衡）。
pub const TRANSMUTE_OWED_CAP: u32 = 64;

/// 充谐台每种基谐能存多少（暂定，待平衡）：够把一级谐导棒充满两次。
pub const CHARGER_CAP: u32 = 100;

/// 改装舱每种谐质的自动补给上限（暂定，待平衡）。
pub const AUGMENT_ESSENCE_CAP: u32 = 100;

/// 缝纫台最多存的布（暂定）。
pub(crate) const SEWING_CAP: u32 = 64;

/// 富集台最多排的矿石（暂定）。
pub(crate) const ENRICH_CAP: u32 = 64;

/// 注谐机械臂各级的（摆一件的毫秒数，每秒耗能）。设计只给了一级，二、三级是暂定，待平衡。
pub const ARM_TIERS: [(u64, u64); 3] = [(500, 5), (350, 8), (200, 12)];

/// 炽谐质燃烧单份产出的能量单位（暂定，待平衡）。
pub const BURNER_ENERGY_PER_HEAT: u64 = mw_magic::ENERGY_PER_HEAT;
/// 谐质燃烧器每秒最多燃耗的炽谐质份数（暂定，待平衡）。
pub const BURNER_MAX_PER_S: u64 = mw_magic::BURNER_MAX_PER_S;
/// 谐质燃烧器燃料槽上限（份，暂定，待平衡）。
pub const BURNER_FUEL_CAP: u64 = 64;

/// 谐场勘测仪覆盖的区数（所在区与相邻 8 区，固定 9 区）。
pub const SURVEY_ZONE_COUNT: usize = mw_magic::magic_essence_research_2::SURVEY_ZONES;
/// 共振晶注谐要求的最低稳定度（暂定，待平衡）。
pub const CRYSTAL_REQUIRED_STABILITY: i32 = mw_magic::magic_essence_research_2::CRYSTAL_STABILITY;

/// 谐木与谐植正常生长所需的谐场占比下限（百分数，暂定，待平衡）。
pub const GROW_MIN_FIELD_PCT: u64 = mw_magic::magic_essence_research_later::GROW_MIN_PCT;
/// 谐木树苗成熟所需游戏毫秒数（暂定，待平衡）。
pub const HARMONY_SAPLING_MS: u64 = mw_magic::magic_essence_research_later::SAPLING_MS;
/// 谐植作物成熟所需游戏毫秒数（暂定，待平衡）。
pub const HARMONY_CROP_MS: u64 = mw_magic::magic_essence_research_later::CROP_MS;
/// 稳定运转里程碑所需的连续无失稳时长（游戏毫秒，暂定，待平衡）：默认 10 小时。
pub const STABLE_RUN_TARGET_MS: u64 = mw_magic::magic_essence_research_later::STABLE_RUN_MS;

/// 保鲜箱容量格数（暂定，待平衡）。
pub const STASIS_BOX_SLOTS: u32 = mw_rites::magic_life_essence_altar_later::STASIS_SLOTS;
/// 便携祭坛储量上限（毫升，暂定，待平衡）。
pub const PORTABLE_ALTAR_CAP_ML: u32 = mw_rites::magic_life_essence_altar_later::PORTABLE_CAP_ML;
/// 便携祭坛灌注速率（毫升每秒，暂定，待平衡）。
pub const PORTABLE_ALTAR_SPEED_PER_S: u32 =
    mw_rites::magic_life_essence_altar_later::PORTABLE_SPEED_PER_S;
/// 陶罐液体容量（毫升，暂定，待平衡）。
pub const JAR_CAP_ML: u32 = mw_rites::magic_life_essence_altar_later::JAR_ML;
/// 区域催长装置触发周期（游戏毫秒，暂定，待平衡）。
pub const GROWER_PERIOD_MS: u64 = mw_rites::magic_life_essence_altar_later::GROWER_PERIOD_MS;
/// 区域催长装置单次消耗生质（毫升，暂定，待平衡）。
pub const GROWER_COST_ML: u32 = mw_rites::magic_life_essence_altar_later::GROWER_COST_ML;
/// 区域装置单边覆盖格数（暂定，待平衡）。
pub const AREA_DEVICE_SIDE: i64 = mw_rites::magic_life_essence_altar_later::AREA_SIDE as i64;
/// 宝珠符文每枚提高的账户上限百分比（暂定，待平衡）。
pub const ORB_RUNE_BONUS_PCT: u32 = mw_rites::magic_life_essence_altar_later::ORB_RUNE_PCT;
/// 宝珠符文最多生效枚数（暂定，待平衡）。
pub const ORB_RUNE_MAX_COUNT: u32 = mw_rites::magic_life_essence_altar_later::ORB_RUNE_MAX;
/// 速采刻印每秒消耗生质（毫升，暂定，待平衡）。
pub const HASTE_SIGIL_ML_PER_S: u32 = mw_rites::magic_life_essence_altar_later::HASTE_ML_PER_S;

/// 失稳预警阈值（与 `mw_rites::warp::Table` 对齐，暂定，待平衡）。
pub const WARP_WARN_AT: u32 = 20;
/// 失稳停机阈值（与 `mw_rites::warp::Table` 对齐，暂定，待平衡）。
pub const WARP_STOP_AT: u32 = 40;

/// 魔法主线通关所需的核心研究节点清单（暂定，待平衡）。
pub const VICTORY_CORE_RESEARCHES: &[&str] = &[
    "base:research_essence_basic",
    "base:research_infusion_basic",
    "base:research_field_basic",
    "base:research_network_link",
    "base:research_node_craft",
    "base:research_life_altar",
    "base:research_ritual_basic",
    "base:research_sigil",
    "base:research_harmony_wood",
    "base:research_alloy",
];
/// 魔法主线通关所需的谐场勘测区数（暂定，待平衡）。
pub const VICTORY_MIN_SURVEYED_ZONES: usize = SURVEY_ZONE_COUNT;
/// 魔法主线通关所需的生质祭坛核心最低档位（暂定，待平衡）。
pub const VICTORY_LIFE_CORE_TIER: u8 = 3;
/// 魔法主线通关所需的高阶仪式完成次数（暂定，待平衡）。
pub const VICTORY_HIGH_RITUAL_COUNT: u32 = 1;
/// 魔法主线通关所需的里程碑达成数（对应 7 类主线事件，暂定，待平衡）。
pub const VICTORY_MIN_MILESTONES: usize = 7;
/// 魔法主线通关判定总条件数（暂定，待平衡）。
pub const MAGIC_VICTORY_CRITERIA_COUNT: u8 = 5;
