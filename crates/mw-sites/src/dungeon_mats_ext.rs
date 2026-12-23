//! [`DungeonMats`] 可选信号元件与 `late_terrain` 洞穴方块回退解析方法。

use crate::dungeon_mats::DungeonMats;
use crate::palette::BlockPalette;
use mw_world::BlockId;

impl DungeonMats {
    /// 信号拉杆，缺失时回退火把。
    pub fn sig_lever(&self, p: &BlockPalette) -> BlockId {
        p.signals.and_then(|s| s.lever).unwrap_or(self.torch)
    }

    /// 信号压力板，缺失时回退活板门。
    pub fn sig_plate(&self, p: &BlockPalette) -> BlockId {
        p.signals
            .and_then(|s| s.pressure_plate)
            .unwrap_or(self.hatch)
    }

    /// 信号导线，缺失时回退标石。
    pub fn sig_wire(&self, p: &BlockPalette) -> BlockId {
        p.signals.and_then(|s| s.signal_wire).unwrap_or(self.marker)
    }

    /// 蓝信号导线，缺失时回退普通导线或标石。
    pub fn sig_wire_blue(&self, p: &BlockPalette) -> BlockId {
        self.signal_wire_blue
            .or_else(|| p.signals.and_then(|s| s.signal_wire))
            .unwrap_or(self.marker)
    }

    /// 信号锁存器，缺失时回退木门。
    pub fn sig_latch(&self, p: &BlockPalette) -> BlockId {
        p.signals
            .and_then(|s| s.signal_latch)
            .unwrap_or(self.door_lower)
    }

    /// 信号灯，缺失时回退灯笼。
    pub fn sig_lamp(&self, p: &BlockPalette) -> BlockId {
        p.signals
            .and_then(|s| s.signal_lamp)
            .unwrap_or(self.lantern)
    }

    /// 洞穴苔藓叠加方块，缺失时回退底座苔石。
    pub fn cave_moss(&self, p: &BlockPalette) -> BlockId {
        p.late_cave
            .and_then(|c| c.cave_moss)
            .unwrap_or(self.moss_stone)
    }

    /// 发光菇叠加方块，缺失时回退孢球。
    pub fn cave_mushroom(&self, p: &BlockPalette) -> BlockId {
        p.late_cave
            .and_then(|c| c.glow_mushroom)
            .unwrap_or(self.spore_bulb)
    }

    /// 洞晶叠加方块，缺失时回退深渊荧光地衣。
    pub fn cave_crystal(&self, p: &BlockPalette) -> BlockId {
        p.late_cave
            .and_then(|c| c.cave_crystal)
            .unwrap_or(self.deep_glow_lichen)
    }

    /// 石笋叠加方块，缺失时回退石灰岩。
    pub fn stalagmite(&self, p: &BlockPalette) -> BlockId {
        p.late_cave
            .and_then(|c| c.stalagmite)
            .unwrap_or(self.limestone)
    }

    /// 钟乳石叠加方块，缺失时回退石灰岩。
    pub fn stalactite(&self, p: &BlockPalette) -> BlockId {
        p.late_cave
            .and_then(|c| c.stalactite)
            .unwrap_or(self.limestone)
    }
}
