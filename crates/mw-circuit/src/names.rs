//! 电路方块全名。带 `_ON` 的是通电或按下状态，拆掉后掉本体物品。

/// 信号线（未通电）。
pub const WIRE: &str = "base:signal_wire";
/// 信号线（通电）。
pub const WIRE_ON: &str = "base:signal_wire_on";
/// 拉杆（关）。
pub const LEVER: &str = "base:lever";
/// 拉杆（开）。
pub const LEVER_ON: &str = "base:lever_on";
/// 按钮（弹起）。
pub const BUTTON: &str = "base:button";
/// 按钮（按下）。
pub const BUTTON_ON: &str = "base:button_on";
/// 木压力板（无人）。
pub const PLATE: &str = "base:pressure_plate_wood";
/// 木压力板（踩住）。
pub const PLATE_ON: &str = "base:pressure_plate_wood_on";
/// 信号灯（灭）。
pub const LAMP: &str = "base:signal_lamp";
/// 信号灯（亮）。
pub const LAMP_ON: &str = "base:signal_lamp_on";

/// `(通电状态, 本体)` 对照，供宿主给状态方块绑定掉落物品。
pub const STATES: [(&str, &str); 5] = [
    (WIRE_ON, WIRE),
    (LEVER_ON, LEVER),
    (BUTTON_ON, BUTTON),
    (PLATE_ON, PLATE),
    (LAMP_ON, LAMP),
];

/// 是不是信号线。
pub fn is_wire(name: &str) -> bool {
    matches!(name, WIRE | WIRE_ON)
}

/// 是不是正在供电的信号源。
pub fn is_live_source(name: &str) -> bool {
    matches!(name, LEVER_ON | BUTTON_ON | PLATE_ON)
}

/// 是不是信号线或信号源（不论开关）。
pub fn is_conductor(name: &str) -> bool {
    is_wire(name) || matches!(name, LEVER | BUTTON | PLATE) || is_live_source(name)
}
