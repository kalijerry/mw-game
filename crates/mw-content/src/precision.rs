//! 单台机器上要按设备精度分级的精密产品。没登记的配方行为不变。
//!
//! 加一种：在 [`GRADED`] 里加一行。凡是单台机器上首个物品产出是它的配方，开工时都按
//! 机器档位定合格数（分档见 `mw_yield::PRECISION`）：到 `full_tier` 档满产，低一档出
//! 八分之七，低两档出四分之三，再低不开工。配方的标称件数取大一些（比如 8），
//! 只出一件的配方不到 `full_tier` 档做不出合格品，机器按档位不够处理。

/// 一种分级产品。
#[derive(Clone, Copy, Debug)]
pub struct Graded {
    /// 产品的物品键。
    pub product: &'static str,
    /// 满产要的机器档位，不能高于做这种配方的机器里最高的一档。
    pub full_tier: u8,
    /// 少出的件数换成哪种可回收废料。
    pub scrap: &'static str,
}

/// 激光工位的产品和它的废件。只对照到激光的机器生效，合格数由光路精度定
/// （分档见 `mw_yield::ALIGNMENT`）；同样的东西在别的机器上做不受影响。
pub const BEAM_GRADED: &[(&str, &str)] = &[
    ("checked_flat", "lens_scrap"),
    ("gear_steel", "gating_scrap"),
    ("gear_titanium", "gating_scrap"),
    ("pipe", "gating_scrap"),
    ("laser_source", "gating_scrap"),
    ("data_card", "gating_scrap"),
];

/// 全部分级产品。
pub const GRADED: &[Graded] = &[
    // 热障涂层：五档铸造厂喷坏八分之一，坏件回炉。
    Graded {
        product: "turbine_blade",
        full_tier: 6,
        scrap: "gating_scrap",
    },
    // 滚动轴承配合紧：一级磨床出八分之七，二级满产。
    Graded {
        product: "ball_bearing",
        full_tier: 2,
        scrap: "mixed_chips",
    },
    // 光电共封装：对准精度不够就漏光，废件回收铂和石英。
    Graded {
        product: "optical_module",
        full_tier: 6,
        scrap: "optical_scrap",
    },
    // 功率模块：老化筛出的坏件拆回铜和银。
    Graded {
        product: "power_module_sic",
        full_tier: 6,
        scrap: "power_scrap",
    },
    Graded {
        product: "power_module_si",
        full_tier: 4,
        scrap: "power_scrap",
    },
    // 焊缝探伤：四档焊机八出七，五档全过。
    Graded {
        product: "welded_case_t5",
        full_tier: 5,
        scrap: "flawed_case_t5",
    },
    Graded {
        product: "housing_weldment",
        full_tier: 5,
        scrap: "flawed_weldment",
    },
    // 跑合试验分级：合格里挑优级，挑不上的就是普通五档驱动件。
    Graded {
        product: "drive_t5_prime",
        full_tier: 5,
        scrap: "drive_t5",
    },
    Graded {
        product: "rf_die",
        full_tier: 6,
        scrap: "gaas_offcut",
    },
];
