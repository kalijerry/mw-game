//! 二次资源回收的两样中间料（数量暂定）：废磁钢和电路板灰。工序在
//! `data/topics/secondary_recovery.json`。
//!
//! 来源是遗迹捡回的残件和自己拆下的旧电机，回来的比当初投的少，只能补充、不能代替矿石线。

use crate::whole_machines::{Entry, Good, Topic, Use};

const MACHINES: [Entry; 0] = [];

const GOODS: [Good; 2] = [
    ("magnet_scrap", "废磁钢", 0x58_60_70),
    ("board_ash", "电路板灰", 0x6a_66_58),
];

const USES: [Use; 0] = [];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
    uses: &USES,
};
