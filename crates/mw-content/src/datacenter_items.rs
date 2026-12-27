//! 数据中心的设备、厂房条件部件与中间料（数量全部暂定）。工序归厂房那一侧，算力归 `mw-mod-datacenter`。

use crate::whole_machines::{parts, parts_t6, Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 17] = [
    ("plant_terminal_data", "数据中心终端", &parts(16, 8, 6)),
    ("dc_bench_t5", "服务器装配台", &parts(24, 8, 4)),
    ("dc_bench_t6", "高速服务器装配台", &parts_t6(24, 8, 4)),
    ("dc_burnin_t5", "整机老化架", &parts(24, 8, 4)),
    ("dc_bench_sched", "调度机装配台", &parts(16, 8, 4)),
    ("dc_rack_sched", "调度机柜", &parts(16, 2, 1)),
    ("dc_bench_accel", "加速机装配台", &parts(24, 8, 8)),
    ("dc_rack_accel", "加速型机柜", &parts(24, 4, 4)),
    ("dc_bench_air", "风冷改装台", &parts(8, 4, 2)),
    ("dc_rack_air", "风冷机柜", &parts(16, 4, 1)),
    ("dc_rack_t6", "服务器机柜", &parts_t6(16, 2, 1)),
    ("dc_bench_optical", "光模块装配台", &parts_t6(24, 8, 8)),
    ("dc_rack_optical", "光互连机柜", &parts_t6(16, 8, 8)),
    ("dc_tower_t6", "冷却塔", &parts_t6(24, 8, 1)),
    ("dc_switch_t6", "汇聚交换机柜", &parts_t6(16, 8, 8)),
    ("plant_hvac", "精密空调", &parts(16, 4, 1)),
    ("plant_esd_floor", "防静电地板", &parts(4, 1, 1)),
];

/// 厂内流转的料：编号、名字、颜色。
const GOODS: [Good; 5] = [
    ("server_node", "服务器", 0x3a_4a_58),
    ("server_node_sched", "调度型服务器", 0x4a_5a_3a),
    ("server_node_accel", "加速型服务器", 0x6a_3a_58),
    ("server_node_air", "风冷服务器", 0x8a_90_98),
    ("server_node_optical", "光互连服务器", 0x2e_6a_74),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &[],
};
