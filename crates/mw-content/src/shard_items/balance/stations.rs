//! 加工站点的能级、功率和默认工时。

use super::StationBalance;

/// 暂定工位参数。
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
    StationBalance {
        station: "drying_rack",
        tier: 0,
        power: 0,
        default_ms: 8_000,
    },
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
    StationBalance {
        station: "loom",
        tier: 0,
        power: 0,
        default_ms: 4_000,
    },
    // 石器与青铜时代站点：手工或畜力/水力驱动，不耗电。
    StationBalance {
        station: "earth_kiln",
        tier: 0,
        power: 0,
        default_ms: 4_000,
    },
    StationBalance {
        station: "tanning_vat",
        tier: 0,
        power: 0,
        default_ms: 12_000,
    },
    StationBalance {
        station: "bloomery",
        tier: 0,
        power: 0,
        default_ms: 6_000,
    },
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
    StationBalance {
        station: "bone_bench",
        tier: 0,
        power: 0,
        default_ms: 4_000,
    },
    StationBalance {
        station: "grain_mill",
        tier: 0,
        power: 0,
        default_ms: 3_000,
    },
    // 锻砧：铁器时代手工锻打工位，不耗电，耗时暂定（待平衡）。
    StationBalance {
        station: "anvil",
        tier: 0,
        power: 0,
        default_ms: 3_000,
    },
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
