//! 机器配方的暂定平衡表（待平衡，暂定值）。
//!
//! 分片只给出机器名与输入输出，没有能耗和工时。装配时由此表按工位补齐。
//! 参照已有一档配方：能耗恰为工时每 50 毫秒一份乘以功率档，一档设备功率为 1；
//! 如压板 3000 毫秒耗 60，线材拉丝 1000 毫秒耗 20，二档线缆 4000 毫秒耗 80。
//! 所有数值集中在这里，后续平衡只改本文件，不改装配逻辑。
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

/// 游戏步长，单位毫秒；能耗按步计。
pub const STEP_MS: u64 = 50;
/// 暂定配方的编号前缀，便于后续整体检索和替换。
pub const PROVISIONAL_PREFIX: &str = "shardm_";

/// 暂定平衡表。未列出的工位不接入。
mod stations;
pub use stations::STATION_BALANCE;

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
pub mod cooler {
    /// 冷却一块热锭期间的功率，单位每秒（待平衡）。
    pub const POWER_PER_S: u64 = 8;
    /// 冷却液输入罐与暖水输出罐的容量，毫升（待平衡）；与 `shell_machines.json` 的罐容一致。
    pub const TANK_ML: u32 = 2000;
    /// 冷却器配方编号起点，避开物品配方与流体配方的编号段。
    pub const RECIPE_BASE: u32 = 200_000;

    /// 第 `tier` 档（2 至 4）冷却器同时冷却的热锭块数，即机器的工位数（待平衡）：二档 1、三档 2、四档 4。
    /// 与 `shell_machines.json` 里三档冷却器的 `slots` 一致。
    pub const fn parallel(tier: u8) -> u32 {
        match tier {
            3 => 2,
            4 => 4,
            _ => 1,
        }
    }
}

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
