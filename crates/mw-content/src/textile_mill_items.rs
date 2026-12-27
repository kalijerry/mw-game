//! 纺织厂房的设备方块（配料暂定）。全用铁器时代的料；工序在工厂宿主的 `plants/textile.rs`。

use crate::whole_machines::{Entry, Topic};

/// 铁板、齿轮、传动轴三样，按件。
const fn iron(plates: u32, gears: u32, shafts: u32) -> [(&'static str, u32); 3] {
    [
        ("iron_plate", plates),
        ("gear", gears),
        ("drive_shaft", shafts),
    ]
}

/// 编号、名字和配料。
const MACHINES: [Entry; 7] = [
    ("plant_terminal_textile", "纺织厂房终端", &iron(8, 4, 2)),
    ("textile_card_t3", "梳棉机", &iron(12, 8, 2)),
    ("textile_frame_t3", "细纱机", &iron(16, 12, 4)),
    ("textile_doubler_t3", "并捻机", &iron(8, 8, 2)),
    ("textile_loom_t3", "动力织机", &iron(12, 8, 2)),
    ("textile_wide_loom_t3", "宽幅织机", &iron(20, 12, 4)),
    ("textile_bleach_vat_t3", "漂白机", &iron(16, 4, 2)),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &[],
    uses: &[],
};
