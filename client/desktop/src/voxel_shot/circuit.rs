//! `MW_DEMO=circuit`：在玩家南边搭一片正在运行的信号电路，核对元件外观、连线和通断的样子。

use super::running::{beats, offset, put, Cell};
use mw_net_glue::Scene;

/// 每行一条电路，自西向东排：`~` 是线，`/` 是拉开的拉杆，`o` 是灯，字母见 [`name`]。
/// 数字前缀的行是平面图里的 z，向南递增。
const PLAN: [&str; 11] = [
    "/~~d~~~~~o",
    "          ",
    "/~~g~~o   ",
    "/~b~x~~o  ",
    "          ",
    "~~~~~     ",
    "~i~D~~~o  ",
    "          ",
    "/~l~o c s ",
    "          ",
    "/~p~C~~o K",
];

fn name(c: char) -> Option<&'static str> {
    Some(match c {
        '~' => "signal_wire",
        'b' => "signal_wire_blue",
        '/' => "lever_on",
        'o' => "signal_lamp",
        'i' => "signal_inverter:west",
        'd' => "signal_delay_4:west",
        'D' => "signal_delay:west",
        'g' => "signal_gate:west",
        'x' => "signal_gate_xor:west",
        'l' => "signal_latch:west",
        'p' => "signal_pin:west",
        'C' => "signal_chip_on",
        'K' => "signal_chip",
        'c' => "signal_compare:west",
        's' => "signal_compare_subtract:west",
        _ => return None,
    })
}

pub(super) fn build(scene: &mut Scene<'_>, at: Cell) {
    for x in -8..=8 {
        for z in 1..18 {
            for y in -1..8 {
                let block = if y < 0 { "snow" } else { "air" };
                put(scene, offset(at, [x, y, z]), block);
            }
        }
    }
    for (z, row) in (0..).zip(PLAN) {
        for (x, c) in (0..).zip(row.chars()) {
            if let Some(block) = name(c) {
                put(scene, offset(at, [x - 5, 0, 3 + z]), block);
            }
        }
    }
    // 信号逐拍传开，灯和元件换上通电的样子。
    beats(scene, 20);
}
