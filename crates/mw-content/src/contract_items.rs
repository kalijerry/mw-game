//! 工程合同的三种台子和成套箱（暂定数值）。规则在 `mw-contract`，合同清单在 `data/contracts/`。
//! 成套箱没有合成配方：合同台收齐一期才封出来。时代工程的工艺图纸也只由合同台结给，物品登记在分片物品表。

use crate::whole_machines::{Entry, Topic};

/// 合同清单，按合同台翻看的顺序：先小单大单，后区域项目。
pub const CONTRACT_BOOKS: [&str; 4] = [
    include_str!("../data/contracts/orders.json"),
    include_str!("../data/contracts/projects.json"),
    include_str!("../data/contracts/flagship.json"),
    include_str!("../data/contracts/eras.json"),
];

/// 区域项目建成后的用途，规则在 `mw-megaproject`。
pub const CONTRACT_SERVICES: &str = include_str!("../data/contracts/services.json");

/// 编号、名字和配料。蒸汽时代就做得出。
const MACHINES: [Entry; 3] = [
    (
        "contract_desk",
        "合同台",
        &[("plate_steel", 8), ("gear_steel", 4), ("tube_steel", 2)],
    ),
    (
        "contract_bench",
        "验收检测台",
        &[("plate_steel", 4), ("rod_steel", 4), ("gear_steel", 2)],
    ),
    (
        "contract_site",
        "工地台",
        &[("plate_steel", 6), ("tube_steel", 4), ("gear_steel", 2)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[
        ("mine_rail_crate", "矿区铁路成套箱", 0x8A_6E_4C),
        ("harbor_crate", "港口扩建成套箱", 0x4C_7A_9E),
        ("remote_station_crate", "远方电站成套箱", 0x9E_8A_4C),
        ("sea_bridge_crate", "跨海大桥成套箱", 0x9E_5A_4C),
        ("offshore_platform_crate", "海上平台成套箱", 0x3C_6E_8E),
        ("maglev_trunk_crate", "磁浮干线成套箱", 0x7A_7E_9E),
        ("sky_array_crate", "望远镜阵成套箱", 0x5A_4C_8E),
        ("era_power_crate", "蒸汽动力站成套箱", 0x8A_5A_3C),
        ("era_grid_crate", "区域电网成套箱", 0x6E_6E_8A),
        ("era_fab_crate", "晶圆厂成套箱", 0x5A_8A_7E),
        ("era_station_crate", "轨道站成套箱", 0x7A_5A_8A),
    ],
    uses: &[],
};
