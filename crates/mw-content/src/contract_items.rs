//! 工程合同的三种台子和四种成套箱（暂定数值）。规则在 `mw-contract`，合同清单在 `data/contracts/`。
//! 成套箱没有合成配方：合同台收齐一期才封出来。

use crate::whole_machines::{Entry, Topic};

/// 合同清单，按合同台翻看的顺序：先小单大单，后区域项目。
pub const CONTRACT_BOOKS: [&str; 2] = [
    include_str!("../data/contracts/orders.json"),
    include_str!("../data/contracts/projects.json"),
];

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
    ],
    uses: &[],
};
