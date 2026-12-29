//! 状态效果图标与倒计时徽章格式化辅助（供桌面端 HUD 与测试共用）。

/// 单个状态效果的 HUD 只读条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusChip {
    /// 效果编号（对齐 `mw_vitals::StatusKind::code()`）。
    pub code: u8,
    /// 本地化短名。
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

/// 返回状态编号（1..=40）对应的语言表键。
pub const fn effect_name_key(code: u8) -> &'static str {
    match code {
        1 => "ui.effect.1",
        2 => "ui.effect.2",
        3 => "ui.effect.3",
        4 => "ui.effect.4",
        5 => "ui.effect.5",
        6 => "ui.effect.6",
        7 => "ui.effect.7",
        8 => "ui.effect.8",
        9 => "ui.effect.9",
        10 => "ui.effect.10",
        11 => "ui.effect.11",
        12 => "ui.effect.12",
        13 => "ui.effect.13",
        14 => "ui.effect.14",
        15 => "ui.effect.15",
        16 => "ui.effect.16",
        17 => "ui.effect.17",
        18 => "ui.effect.18",
        19 => "ui.effect.19",
        20 => "ui.effect.20",
        21 => "ui.effect.21",
        22 => "ui.effect.22",
        23 => "ui.effect.23",
        24 => "ui.effect.24",
        25 => "ui.effect.25",
        26 => "ui.effect.26",
        27 => "ui.effect.27",
        28 => "ui.effect.28",
        29 => "ui.effect.29",
        30 => "ui.effect.30",
        31 => "ui.effect.31",
        32 => "ui.effect.32",
        33 => "ui.effect.33",
        34 => "ui.effect.34",
        35 => "ui.effect.35",
        36 => "ui.effect.36",
        37 => "ui.effect.37",
        38 => "ui.effect.38",
        39 => "ui.effect.39",
        40 => "ui.effect.40",
        _ => "ui.effect.default",
    }
}

/// 根据稳定状态编号（1..=40）经语言表返回紧凑短名。
pub fn effect_short_name(code: u8) -> String {
    crate::i18n::tr(effect_name_key(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_timer_level_and_name_keys() {
        assert_eq!(format_effect_timer(1), "0:01");
        assert_eq!(format_effect_timer(15_000), "0:15");
        assert_eq!(format_effect_timer(180_000), "3:00");
        assert_eq!(format_effect_level(0), "I");
        assert_eq!(format_effect_level(1), "II");
        assert_eq!(effect_name_key(40), "ui.effect.40");
        assert_eq!(effect_name_key(99), "ui.effect.default");
        assert!(!effect_short_name(40).is_empty());
    }
}
