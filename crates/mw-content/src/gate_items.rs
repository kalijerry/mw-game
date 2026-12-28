//! 跃迁门工程的设备（数值暂定）：十九座大厂各一台专用线工位，工地上的吊机、冷源和蓄能组。
//! 专用线做什么写在工厂宿主的厂房对照表里，吊机等怎么摆写在 `mw-endgame` 的规则里。

use crate::whole_machines::{parts_t7, Entry, Topic};

const LINE: [(&str, u32); 6] = parts_t7(16, 8, 4);

/// 吊装车组：吊机要带上吊装机、装校臂和推进组。
const CRANE: [(&str, u32); 9] = with_tools(
    parts_t7(48, 32, 8),
    [("warp_lifter", 1), ("warp_rigger", 1), ("warp_pusher", 1)],
);
/// 检测车组：冷源车要带上对准传感环和运输车。
const CHILLER: [(&str, u32); 8] = with_tools(
    parts_t7(32, 16, 8),
    [("warp_aligner", 1), ("warp_hauler", 1)],
);

/// 部件清单后面接上工装件。
const fn with_tools<const N: usize, const M: usize>(
    parts: [(&'static str, u32); 6],
    tools: [(&'static str, u32); N],
) -> [(&'static str, u32); M] {
    let mut out = [("", 0); M];
    let mut i = 0;
    while i < M {
        out[i] = if i < 6 { parts[i] } else { tools[i - 6] };
        i += 1;
    }
    out
}

/// 编号、名字和配料。
const MACHINES: [Entry; 23] = [
    ("gate_line_steel", "钢铁厂桁段专用线", &LINE),
    ("gate_line_cement", "水泥厂门座专用线", &LINE),
    ("gate_line_alum", "铝厂环轨专用线", &LINE),
    ("gate_line_glass", "玻璃厂观察窗专用线", &LINE),
    ("gate_line_ship", "造船厂舱段专用线", &LINE),
    ("gate_line_copper", "铜厂母排专用线", &LINE),
    ("gate_line_battery", "电池厂起动柜专用线", &LINE),
    ("gate_line_solar", "光伏厂光伏翼专用线", &LINE),
    ("gate_line_refinery", "炼化厂密封舱专用线", &LINE),
    ("gate_line_water", "水厂冷源专用线", &LINE),
    ("gate_line_pack", "封装厂逻辑柜专用线", &LINE),
    ("gate_line_pcb", "电路板厂场控专用线", &LINE),
    ("gate_line_display", "面板厂操作台专用线", &LINE),
    ("gate_line_datacenter", "数据中心解算柜专用线", &LINE),
    ("gate_line_silicon", "硅片厂光栅专用线", &LINE),
    ("gate_line_robot", "机器人厂装配组专用线", &LINE),
    ("gate_line_car", "汽车厂运输车专用线", &LINE),
    ("gate_line_rocket", "火箭厂推进组专用线", &LINE),
    ("gate_line_air", "飞机厂吊装机专用线", &LINE),
    ("gate_crane", "跃迁门吊机", &CRANE),
    ("gate_chiller", "跃迁门冷源车", &CHILLER),
    ("gate_surge_bank", "跃迁门蓄能组", &parts_t7(96, 16, 16)),
    (
        "gate_rail",
        "跃迁门工地轨道",
        &[("plate_steel", 8), ("casing_t7", 1)],
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
