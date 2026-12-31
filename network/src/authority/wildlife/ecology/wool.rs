//! 纯底座绵羊 16 色毛色与母鸡下蛋间隔纯规则常量（自 `rules.rs` 拆出以保持单文件精简）。

use super::super::base_ecology::mix64;

/// 绵羊剪毛后吃草再生所需的最短等待时间（游戏毫秒）。
pub(in crate::authority) const SHEEP_REGROW_MS: u64 = 60_000;
/// 成年母鸡定时下蛋间隔下限（游戏毫秒，5 分钟）。
pub(in crate::authority) const EGG_LAY_MIN_MS: u64 = 300_000;
/// 成年母鸡定时下蛋间隔随机跨度（游戏毫秒，5~10 分钟）。
pub(in crate::authority) const EGG_LAY_SPAN_MS: u64 = 300_001;

/// 16 色羊毛布料物品键（下标 0..=15，与 `DyeColor::ALL` 顺序一致）。
pub(in crate::authority) const WOOL_ITEMS: [&str; 16] = [
    "cloth_white",
    "cloth_light_gray",
    "cloth_gray",
    "cloth_black",
    "cloth_brown",
    "cloth_red",
    "cloth_orange",
    "cloth_yellow",
    "cloth_lime",
    "cloth_green",
    "cloth_cyan",
    "cloth_light_blue",
    "cloth_blue",
    "cloth_violet",
    "cloth_magenta",
    "cloth_pink",
];

/// 按羊毛色板编号（0..=15）返回对应布料物品键。
pub(in crate::authority) fn cloth_item_for_wool(color: u8) -> &'static str {
    WOOL_ITEMS
        .get(usize::from(color))
        .copied()
        .unwrap_or("cloth_white")
}

/// 按世界种子与个体编号确定性选取自然生成绵羊毛色（温带常见白/灰/黑/棕，偶现粉）。
pub(in crate::authority) fn spawn_wool_color(seed: u64, id: u64) -> u8 {
    let r = mix64(seed ^ mix64(id).wrapping_mul(0x9e37_79b9_7f4a_7c15)) % 100;
    match r {
        0..=72 => 0,  // white
        73..=82 => 1, // light_gray
        83..=88 => 2, // gray
        89..=93 => 3, // black
        94..=98 => 4, // brown
        _ => 15,      // pink
    }
}

/// 按世界种子、个体编号与序号计算下次下蛋间隔（5~10 分钟游戏毫秒）。
pub(in crate::authority) fn egg_lay_interval_ms(seed: u64, id: u64, seq: u64) -> u64 {
    EGG_LAY_MIN_MS
        + mix64(seed ^ mix64(id) ^ seq.wrapping_mul(0x517c_c1b7_2722_0a95)) % EGG_LAY_SPAN_MS
}
