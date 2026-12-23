//! 可选扩展方块调色板定义（信号元件与洞穴叠加方块）。
//!
//! 默认均为 `None`，保证 `mw-sites` 不依赖 `mw-circuit` 或 `EXTENDED = 2` 扩展包，
//! 未注入时由 `BlockPalette` 确定性回退至底座方块。

use mw_world::BlockId;

/// 可选 `mw-circuit` 信号元件调色板（默认 `None`，不引入包依赖）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SignalPalette {
    /// 拉杆。
    pub lever: Option<BlockId>,
    /// 按钮。
    pub button: Option<BlockId>,
    /// 压力板。
    pub pressure_plate: Option<BlockId>,
    /// 信号导线。
    pub signal_wire: Option<BlockId>,
    /// 信号锁存器。
    pub signal_latch: Option<BlockId>,
    /// 信号灯。
    pub signal_lamp: Option<BlockId>,
}

/// 可选 `EXTENDED = 2`（`late_terrain`）洞穴方块调色板（默认 `None`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LateCavePalette {
    /// 洞穴苔藓。
    pub cave_moss: Option<BlockId>,
    /// 发光菇。
    pub glow_mushroom: Option<BlockId>,
    /// 洞晶。
    pub cave_crystal: Option<BlockId>,
    /// 石笋。
    pub stalagmite: Option<BlockId>,
    /// 钟乳石。
    pub stalactite: Option<BlockId>,
}
