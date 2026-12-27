//! 机器配方的暂定平衡表（待平衡，暂定值）。后续平衡只改本文件，不改装配逻辑。
//!
//! 分片只给出机器名与输入输出，没有能耗和工时。装配时由此表按工位补齐。
//! 参照已有一档配方：能耗恰为工时每 50 毫秒一份乘以功率档，一档设备功率为 1；
//! 如压板 3000 毫秒耗 60，线材拉丝 1000 毫秒耗 20，二档线缆 4000 毫秒耗 80。
mod station_balance_ops;
pub use station_balance_ops::assembled_cost;
pub use station_balance_ops::energy_for;
pub use station_balance_ops::energy_for_time;
pub use station_balance_ops::station_balance;

/// 一个工位的暂定参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StationBalance {
    /// 工位的物品键，不含 `base:` 前缀。
    pub station: &'static str,
    /// 设备档位。
    pub tier: u8,
    /// 每 50 毫秒消耗的能量份数（功率档）。
    pub power: u32,
    /// 分片未给工时时使用的默认工时，单位毫秒。
    pub default_ms: u64,
}

/// 不耗电、徒手或漏斗喂料的早期工位。
const fn manual(station: &'static str, default_ms: u64) -> StationBalance {
    StationBalance {
        station,
        tier: 0,
        power: 0,
        default_ms,
    }
}

/// 游戏步长，单位毫秒；能耗按步计。
pub const STEP_MS: u64 = 50;
/// 暂定配方的编号前缀，便于后续整体检索和替换。
pub const PROVISIONAL_PREFIX: &str = "shardm_";

/// 暂定平衡表。未列出的工位不接入。
pub const STATION_BALANCE: &[StationBalance] = &[
    StationBalance {
        station: "crusher",
        tier: 1,
        power: 1,
        default_ms: 4000,
    },
    StationBalance {
        station: "press",
        tier: 1,
        power: 1,
        default_ms: 2500,
    },
    // 成型控制器自己的配方：只有整座多方块能做的精锻。
    StationBalance {
        station: "forming_controller_t2",
        tier: 2,
        power: 4,
        default_ms: 8000,
    },
    StationBalance {
        station: "former_t1",
        tier: 1,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "lathe_t1",
        tier: 1,
        power: 1,
        default_ms: 2000,
    },
    StationBalance {
        station: "wire_drawer_t1",
        tier: 1,
        power: 1,
        default_ms: 1000,
    },
    // 冶炼线的三个工位（分片说明列只给出输入输出的类别，没有数量、工时与功率，全部暂定）。
    // 工位名取该系列最低一档机器的物品键（与压板、车床的做法一致），同系列各档共用一份配方。
    StationBalance {
        station: "washer_t1",
        tier: 1,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "separator_t3",
        tier: 3,
        power: 2,
        default_ms: 5000,
    },
    // 浮选机：暂定与尾砂分离机同功率。
    StationBalance {
        station: "sieve_t2",
        tier: 2,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "shaking_table_t2",
        tier: 2,
        power: 1,
        default_ms: 8000,
    },
    StationBalance {
        station: "steam_hammer_t3",
        tier: 3,
        power: 2,
        default_ms: 2000,
    },
    StationBalance {
        station: "jig_t3",
        tier: 3,
        power: 2,
        default_ms: 4000,
    },
    StationBalance {
        station: "roaster_t3",
        tier: 3,
        power: 2,
        default_ms: 6000,
    },
    StationBalance {
        station: "flotation_t3",
        tier: 3,
        power: 2,
        default_ms: 5000,
    },
    StationBalance {
        station: "furnace_t2",
        tier: 2,
        power: 1,
        default_ms: 4000,
    },
    // 合金炉：同系列各档共用一份配方（分片未给比例与工时，全部暂定）。
    StationBalance {
        station: "alloyer_t1",
        tier: 1,
        power: 1,
        default_ms: 4000,
    },
    // 铸造控制器：熔化、合金、铸造三种工艺共用一个工位（暂定，合金配方与合金炉相同）。
    StationBalance {
        station: "foundry_controller_t3",
        tier: 3,
        power: 2,
        default_ms: 3000,
    },
    // 回收机：同系列各档共用一份拆解表（损耗未声明，暂定）。
    StationBalance {
        station: "recycler_t2",
        tier: 2,
        power: 1,
        default_ms: 3000,
    },
    // 混合机与离心机：同系列各档共用一份配方（比例、工时与功率分片未给，全部暂定）。
    StationBalance {
        station: "mixer_t2",
        tier: 2,
        power: 1,
        default_ms: 3000,
    },
    StationBalance {
        station: "centrifuge_t2",
        tier: 2,
        power: 2,
        default_ms: 4000,
    },
    // 蜂巢离心机一档：分片没给工时与功率，暂定一档功率、6 秒一批（待平衡）。
    StationBalance {
        station: "centrifuge_t1",
        tier: 1,
        power: 1,
        default_ms: 6000,
    },
    // 生物模拟舱：分片给的是 30 秒一周期。
    StationBalance {
        station: "sim_pod_t4",
        tier: 4,
        power: 4,
        default_ms: 30000,
    },
    // 农业物品机器（分片未给耗时与功率，全部暂定）：锯木台一档功率，晾晒架与织机是手工设备不耗电，纺车一档功率。
    StationBalance {
        station: "sawmill_t1",
        tier: 1,
        power: 1,
        default_ms: 12_000,
    },
    manual("drying_rack", 8_000),
    StationBalance {
        station: "spinner",
        tier: 1,
        power: 1,
        default_ms: 3_000,
    },
    // 充电垫（分片给了额定 30 与 270 单位/秒，这里取每步份数 1 与 14，约 20 与 280 单位/秒，暂定）。
    StationBalance {
        station: "charge_pad_t1",
        tier: 1,
        power: 1,
        default_ms: 100_000,
    },
    StationBalance {
        station: "charge_pad_t3",
        tier: 3,
        power: 14,
        default_ms: 7_000,
    },
    manual("loom", 4_000),
    // 石器与青铜时代站点：手工或畜力/水力驱动，不耗电。
    manual("earth_kiln", 4_000),
    manual("tanning_vat", 12_000),
    manual("bloomery", 8_000),
    StationBalance {
        station: "wheel_blast",
        tier: 1,
        power: 1,
        default_ms: 6_000,
    },
    StationBalance {
        station: "shaft_workshop",
        tier: 1,
        power: 1,
        default_ms: 6_000,
    },
    manual("bone_bench", 4_000),
    manual("lime_kiln", 10_000),
    manual("lime_pit", 6_000),
    StationBalance {
        station: "water_mill",
        tier: 1,
        power: 1,
        default_ms: 1_500,
    },
    manual("sieve", 4_000),
    manual("crucible_furnace", 10_000),
    manual("grain_mill", 3_000),
    // 锻砧：铁器时代手工锻打工位，不耗电，耗时暂定（待平衡）。
    manual("anvil", 3_000),
    // 终局机器（分片只给批量与工时，功率全部暂定）：致密压缩机五档、星核燃料合成器六档。
    StationBalance {
        station: "dense_compressor",
        tier: 5,
        power: 4,
        default_ms: 100_000,
    },
    StationBalance {
        station: "star_fuel_synthesizer",
        tier: 6,
        power: 6,
        default_ms: 20_000,
    },
];

/// 高档机器升级配方的零件表（待平衡，暂定值）：档位、铁板、齿轮、联动件或继电器。
///
/// 配方为三乘三工作台格：中心放上一档的同类机器，外圈八格放一根本档电缆和七份零件，
/// 因此每档三项之和恒为 7。档位越高，板越少、电路板越多；累计成本另由逐档嵌套的上一档机器带入。
pub const UPGRADE_PARTS: &[(u8, u32, u32, u32)] = &[
    (2, 4, 2, 1),
    (3, 3, 2, 2),
    (4, 2, 2, 3),
    (5, 2, 1, 4),
    (6, 1, 1, 5),
    (7, 1, 0, 6),
];

/// 装配机配方的材料与工时（待平衡，暂定值），用于没有上一档同类机器的机器壳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssembledCost {
    /// 铁板数。
    pub plates: u32,
    /// 齿轮数。
    pub gears: u32,
    /// 电路板数。
    pub circuits: u32,
    /// 工时，单位毫秒。
    pub time_ms: u64,
}

/// 冷却器的暂定参数（待平衡，暂定值）。每块热锭的耗时与冷却液量取自分片
/// `industry-structures-1` 的冷却器条目（5000 毫秒、30 毫升），这里不重复。
pub mod cooler;

/// 暖水回流（暂定，待平衡）：冷却器放出的暖水经流体管送进一档蒸馏釜（`still_t1`），
/// 按 `chem1.json` 的配方 `recover_coolant` 恢复成冷却液，再经管送回冷却器。体积一比一，
/// 不损耗，所以整条循环里冷却液与暖水总量守恒；一批 30 毫升正好是冷却器一块热锭放出的暖水量。数值只在此一处声明，`tests/smelter_balance.rs` 核对数据表。
pub mod warm_return {
    /// 回流配方每批处理的暖水毫升数，也是产出的冷却液毫升数。
    pub const BATCH_ML: u32 = 30;
    /// 回流配方的工时，毫秒。
    pub const TIME_MS: u32 = 1000;
    /// 回流配方的能耗（毫秒制下的总量，与 `chem1.json` 的 `energy` 一致）。
    pub const ENERGY: u32 = 20;
    /// 回流配方所在工位，即一档蒸馏釜。
    pub const STATION: &str = "still_t1";
}

/// 冶炼控制器成形后的暂定炉参数（待平衡，暂定值）。升温、降温、保温与超温奖励取自分片，
/// 由 `mw-machine` 的动态炉温固定实现，这里只给功率、炉衬批数与最低配方温度。
pub mod smelter;

/// 信息时代压板线的造价与分摊（待平衡，暂定值）。
pub mod press_line;
