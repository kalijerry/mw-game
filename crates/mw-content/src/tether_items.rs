//! 轨道升降机的地面部件：缆绳锚点和缆段（数量全部暂定）。规则归 `mw-tether`。

use crate::whole_machines::{parts_t6, Entry, Good, Topic, Use};

/// 编号、名字和配料。
const MACHINES: [Entry; 1] = [("tether_anchor_t6", "缆绳锚点", &parts_t6(128, 48, 8))];

/// 装配出来、只有物品的成品。
const GOODS: [Good; 1] = [("tether_segment", "缆段", 0x48_50_68)];

/// 长丝浸胶并成一段缆。
const USES: [Use; 1] = [(
    "tether_segment",
    ("tether_segment", 1),
    &[("nanotube_filament", 2), ("epoxy_resin", 1)],
)];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
