//! 可选扩展方块调色板定义（信号元件与洞穴叠加方块）。
//!
//! 默认均为 `None`，保证 `mw-sites` 不依赖 `mw-circuit` 或 `EXTENDED = 2` 扩展包，
//! 未注入时由 `BlockPalette` 确定性回退至底座方块。

use mw_world::BlockId;

/// 可选信号元件与 `late_terrain` 洞穴方块名称清单（仅供宿主按存在情况查表注入）。
pub const OPTIONAL_BLOCKS: &[&str] = &[
    "base:lever",
    "base:button",
    "base:pressure_plate_wood",
    "base:signal_wire",
    "base:signal_wire_blue",
    "base:signal_latch",
    "base:signal_lamp",
    "base:cave_moss",
    "base:glow_mushroom",
    "base:cave_crystal",
    "base:stalagmite",
    "base:stalactite",
];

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

impl SignalPalette {
    /// 按宿主查表闭包构造可选信号调色板；全部缺失时返回 `None`。
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<BlockId>) -> Option<Self> {
        let p = Self {
            lever: lookup("base:lever"),
            button: lookup("base:button"),
            pressure_plate: lookup("base:pressure_plate_wood"),
            signal_wire: lookup("base:signal_wire"),
            signal_latch: lookup("base:signal_latch"),
            signal_lamp: lookup("base:signal_lamp"),
        };
        (p.lever.is_some()
            || p.button.is_some()
            || p.pressure_plate.is_some()
            || p.signal_wire.is_some()
            || p.signal_latch.is_some()
            || p.signal_lamp.is_some())
        .then_some(p)
    }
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

impl LateCavePalette {
    /// 按宿主查表闭包构造可选洞穴调色板；全部缺失时返回 `None`。
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<BlockId>) -> Option<Self> {
        let p = Self {
            cave_moss: lookup("base:cave_moss"),
            glow_mushroom: lookup("base:glow_mushroom"),
            cave_crystal: lookup("base:cave_crystal"),
            stalagmite: lookup("base:stalagmite"),
            stalactite: lookup("base:stalactite"),
        };
        (p.cave_moss.is_some()
            || p.glow_mushroom.is_some()
            || p.cave_crystal.is_some()
            || p.stalagmite.is_some()
            || p.stalactite.is_some())
        .then_some(p)
    }
}
