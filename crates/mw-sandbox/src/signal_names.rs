//! 信号电路方块名到物品名的换算。

/// 信号元件换了设置也还是同一种物品。
const SIGNAL_MODES: [(&str, &str); 13] = [
    ("indicator_lamp_yellow", "indicator_lamp"),
    ("indicator_lamp_red", "indicator_lamp"),
    ("daylight_sensor_inverted", "daylight_sensor"),
    ("clock_block_2", "clock_block"),
    ("clock_block_5", "clock_block"),
    ("clock_block_10", "clock_block"),
    ("clock_block_30", "clock_block"),
    ("clock_block_60", "clock_block"),
    ("signal_delay_2", "signal_delay"),
    ("signal_delay_4", "signal_delay"),
    ("signal_delay_8", "signal_delay"),
    ("signal_gate_xor", "signal_gate"),
    ("signal_compare_subtract", "signal_compare"),
];

/// 去掉信号电路方块名里的朝向、外观和设置，得到物品名。
pub(crate) fn signal_item(name: &str) -> Option<&str> {
    let name = name.split(':').next()?;
    let name = name
        .strip_suffix("_on")
        .or_else(|| name.strip_suffix("_busy"))
        .or_else(|| name.strip_suffix("_open"))
        .unwrap_or(name);
    if matches!(
        name,
        "iron_door_lower_closed" | "iron_door_upper_closed" | "iron_door_lower" | "iron_door_upper"
    ) {
        return Some("iron_door");
    }
    let mode = SIGNAL_MODES.iter().find(|(mode, _)| *mode == name);
    Some(mode.map_or(name, |(_, item)| item))
}

/// 扩展信号物品到默认放置方块的特殊映射（例如 `iron_door` -> 下半关门）。
pub(crate) fn extra_block_for_item(item: &str) -> Option<&'static str> {
    match item {
        "iron_door" => Some("base:iron_door_lower_closed"),
        _ => None,
    }
}

/// 普通活塞标准键名。
#[allow(dead_code)]
pub(crate) const PISTON_KEY: &str = "piston";

/// 粘性活塞标准键名。
#[allow(dead_code)]
pub(crate) const STICKY_PISTON_KEY: &str = "sticky_piston";

/// 侦测器标准键名。
#[allow(dead_code)]
pub(crate) const OBSERVER_KEY: &str = "observer";

/// 发射器标准键名。
#[allow(dead_code)]
pub(crate) const DISPENSER_KEY: &str = "dispenser";

/// 投掷器标准键名。
#[allow(dead_code)]
pub(crate) const DROPPER_KEY: &str = "dropper";

/// 音符盒标准键名。
#[allow(dead_code)]
pub(crate) const NOTE_BLOCK_KEY: &str = "note_block";

/// 音符盒方块全名。
pub const NOTE_BLOCK: &str = "base:note_block";

/// 普通活塞方块全名（无朝向后缀时朝北）。
pub const PISTON_BLOCK: &str = "base:piston";

/// 粘性活塞方块全名（无朝向后缀时朝北）。
pub const STICKY_PISTON_BLOCK: &str = "base:sticky_piston";

/// 活塞臂/伸出头方块全名（无朝向后缀时朝北）。
pub const PISTON_HEAD_BLOCK: &str = "base:piston_head";

/// 移动中方块占位全名（不可破坏、不可推动）。
pub const MOVING_BLOCK: &str = "base:moving_block";

/// 粘液块方块全名。
pub const SLIME_BLOCK: &str = "base:slime_block";

/// 蜂蜜块方块全名。
pub const HONEY_BLOCK: &str = "base:honey_block";

/// 全部 6 类信号执行器标准键名。
#[allow(dead_code)]
pub(crate) const ACTUATOR_KEYS: [&str; 6] = [
    PISTON_KEY,
    STICKY_PISTON_KEY,
    OBSERVER_KEY,
    DISPENSER_KEY,
    DROPPER_KEY,
    NOTE_BLOCK_KEY,
];

/// 判断方块全名是否属于活塞本体（普通或粘性，含 `:朝向` 变体）。
pub fn is_piston_body(name: &str) -> bool {
    let base = name.split(':').take(2).collect::<Vec<_>>();
    matches!(base.as_slice(), ["base", "piston" | "sticky_piston"])
}

/// 判断方块全名是否属于粘性活塞本体（含 `:朝向` 变体）。
pub fn is_sticky_piston_body(name: &str) -> bool {
    let base = name.split(':').take(2).collect::<Vec<_>>();
    matches!(base.as_slice(), ["base", "sticky_piston"])
}

/// 判断方块全名是否属于活塞臂/伸出头（含 `:朝向` 变体）。
pub fn is_piston_head(name: &str) -> bool {
    let base = name.split(':').take(2).collect::<Vec<_>>();
    matches!(base.as_slice(), ["base", "piston_head"])
}

/// 判断方块全名是否为移动中方块占位。
pub fn is_moving_block(name: &str) -> bool {
    name == MOVING_BLOCK
}

/// 判断方块全名是否为粘液块。
pub fn is_slime_block(name: &str) -> bool {
    name == SLIME_BLOCK
}

/// 判断方块全名是否为蜂蜜块。
pub fn is_honey_block(name: &str) -> bool {
    name == HONEY_BLOCK
}

/// 判断方块全名是否为音符盒。
pub fn is_note_block(name: &str) -> bool {
    name == NOTE_BLOCK
}

/// 判断方块名或标准键名（忽略朝向与 `_on`/`_busy` 状态后缀）是否属于信号执行器。
#[allow(dead_code)]
pub(crate) fn is_actuator_key(name: &str) -> bool {
    let Some(base) = signal_item(name) else {
        return false;
    };
    ACTUATOR_KEYS.contains(&base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actuator_keys_match_and_strip_suffixes() {
        for key in ACTUATOR_KEYS {
            assert!(is_actuator_key(key), "expected actuator key: {key}");
        }
        assert!(is_actuator_key("piston:north"));
        assert!(is_actuator_key("sticky_piston:up"));
        assert!(is_actuator_key("observer_on:east"));
        assert!(is_actuator_key("dispenser_busy:south"));
        assert!(is_actuator_key("dropper:up"));
        assert!(is_actuator_key("dropper_on:down"));
        assert!(is_actuator_key("note_block_on"));
        assert!(is_note_block(NOTE_BLOCK));
        assert!(!is_note_block("base:note_block_on"));
        assert!(!is_actuator_key("indicator_lamp_red"));
        assert!(!is_actuator_key("stone"));
        assert!(!is_actuator_key(""));
    }

    #[test]
    fn existing_signal_modes_unchanged() {
        assert_eq!(signal_item("indicator_lamp_yellow"), Some("indicator_lamp"));
        assert_eq!(signal_item("signal_gate_xor:west"), Some("signal_gate"));
        assert_eq!(signal_item("clock_block_10_on"), Some("clock_block"));
    }
}
