//! 状态效果图标与倒计时徽章格式化辅助（供桌面端 HUD 与测试共用）。

/// 单个状态效果的 HUD 只读条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusChip {
    /// 效果编号（对齐 `mw_vitals::StatusKind::code()`）。
    pub code: u8,
    /// 中文短名。
    pub name: String,
    /// 等级增幅（0 为一级）。
    pub amplifier: u8,
    /// 剩余时长（毫秒）。
    pub remaining_ms: u64,
    /// 是否负面效果。
    pub negative: bool,
}

/// 将剩余毫秒格式化为 `MM:SS`（不足 1 秒向上取整至 `0:01`）。
pub fn format_effect_timer(remaining_ms: u64) -> String {
    let secs = remaining_ms.div_ceil(1_000);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// 将等级增幅 `0..=9` 转为罗马数字或十进制数字。
pub fn format_effect_level(amplifier: u8) -> &'static str {
    match amplifier {
        0 => "I",
        1 => "II",
        2 => "III",
        3 => "IV",
        4 => "V",
        _ => "V+",
    }
}

/// 根据稳定状态编号（1..=40）返回紧凑中文短名。
pub fn effect_short_name(code: u8) -> &'static str {
    match code {
        1 => "防火",
        2 => "再生",
        3 => "夜视",
        4 => "中毒",
        5 => "力量",
        6 => "缓降",
        7 => "迅捷",
        8 => "水息",
        9 => "缓慢",
        10 => "急迫",
        11 => "疲劳",
        12 => "瞬疗",
        13 => "瞬伤",
        14 => "跳跃",
        15 => "反胃",
        16 => "抗性",
        17 => "隐身",
        18 => "失明",
        19 => "黑暗",
        20 => "饥饿",
        21 => "虚弱",
        22 => "凋蚀",
        23 => "生命+",
        24 => "吸收",
        25 => "饱和",
        26 => "发光",
        27 => "飘浮",
        28 => "幸运",
        29 => "霉运",
        30 => "潮涌",
        31 => "助泳",
        32 => "不祥",
        33 => "劫掠",
        34 => "试炼",
        35 => "英雄",
        36 => "风能",
        37 => "蛛网",
        38 => "渗液",
        39 => "虫蚀",
        40 => "霜冻",
        _ => "效果",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timer_level_and_names() {
        assert_eq!(format_effect_timer(1), "0:01");
        assert_eq!(format_effect_timer(15_000), "0:15");
        assert_eq!(format_effect_timer(180_000), "3:00");
        assert_eq!(format_effect_level(0), "I");
        assert_eq!(format_effect_level(1), "II");
        assert_eq!(effect_short_name(40), "霜冻");
        assert_eq!(effect_short_name(99), "效果");
    }
}
