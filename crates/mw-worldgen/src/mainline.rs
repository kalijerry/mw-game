//! 底座四幕主线世界生成共享契约：预设常量、注入方块槽位表、圣所锚点与主世界装配入口。
//!
//! 本模块不依赖 `mw-sandbox` 或 `mw-mainline`，仅接收调用方注入的 [`BlockId`] 与 [`Coord`] 锚点；
//! 未注入任何主线方块时，对既有主世界生成结果保持逐字节零变化。

use crate::generator::WorldGen;
use crate::mainline_ore::MainlineOreStage;
use crate::mainline_sanctum::MainlineSanctumStage;
use crate::palette::{BlockId, Palette};
use mw_world::{BlockRegistry, Coord};

/// 炽隙维度生成器预设名称。
pub const CINDER_RIFT_PRESET: &str = "cinder_rift";
/// 终境虚空圣所维度生成器预设名称。
pub const VOID_SANCTUM_PRESET: &str = "void_sanctum";

/// 圣所密室外边长（格），与 `mw-mainline` 契约一致。
pub const SANCTUM_CHAMBER_SIZE: Coord = 11;
/// 圣所密室总高度（格：`y..=y+8`），与 `mw-mainline` 契约一致。
pub const SANCTUM_CHAMBER_HEIGHT: Coord = 9;
/// 圣所 4 座正交未点亮门座相对锚点的偏移。
pub const SANCTUM_PEDESTAL_OFFSETS: [[Coord; 3]; 4] =
    [[2, 0, 0], [-2, 0, 0], [0, 0, 2], [0, 0, -2]];

/// 终境虚空竞技场中央岛屿表面基准中心。
pub const VOID_ARENA_CENTER: [Coord; 3] = [0, 64, 0];
/// 终境虚空竞技场中央岛屿表面半径（格）。
pub const VOID_ARENA_RADIUS: Coord = 24;
/// 终境虚空竞技场 4 座护盾晶柱相对中心的水平半径（格）。
pub const VOID_CRYSTAL_RADIUS: Coord = 12;
/// 终境虚空竞技场晶柱石座底面高度（格）。
pub const VOID_PILLAR_BASE_Y: Coord = 65;
/// 终境虚空竞技场晶柱石座顶面高度（格）。
pub const VOID_PILLAR_TOP_Y: Coord = 67;
/// 终境虚空竞技场 4 颗护盾晶柱所在高度（格）。
pub const VOID_CRYSTAL_Y: Coord = 68;
/// 终境虚空竞技场 4 颗护盾晶柱的精确世界坐标，与 `mw-mainline` 一致。
pub const VOID_CRYSTAL_POSITIONS: [[Coord; 3]; 4] = [
    [VOID_CRYSTAL_RADIUS, VOID_CRYSTAL_Y, 0],
    [-VOID_CRYSTAL_RADIUS, VOID_CRYSTAL_Y, 0],
    [0, VOID_CRYSTAL_Y, VOID_CRYSTAL_RADIUS],
    [0, VOID_CRYSTAL_Y, -VOID_CRYSTAL_RADIUS],
];
/// 终境虚空圣所安全出生点（脚下 `y=64` 为实心圣所砖，头顶无遮挡）。
pub const VOID_SANCTUM_SPAWN: [Coord; 3] = [0, 65, 18];

/// 炽隙维度熔岩盆地基准液面高度（格）。
pub const CINDER_LAVA_LEVEL: Coord = 32;
/// 炽隙维度安全出生台面高度（格）。
pub const CINDER_TERRACE_Y: Coord = 40;
/// 炽隙维度安全出生点（脚下 `y=40` 实心平台，头顶净空 ≥ 12 格）。
pub const CINDER_RIFT_SPAWN: [Coord; 3] = [0, CINDER_TERRACE_Y + 1, 0];

/// 底座主线可选注入方块槽位表；默认全 `None`，确保未启用时零影响。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MainlineBlocks {
    /// 深层晶矿（`base:ore_deep_crystal`）。
    pub ore_deep_crystal: Option<BlockId>,
    /// 裂隙岩（`base:rift_stone`）。
    pub rift_stone: Option<BlockId>,
    /// 炽隙传送门门面（`base:cinder_portal`）。
    pub cinder_portal: Option<BlockId>,
    /// 圣所砖（`base:sanctum_brick`）。
    pub sanctum_brick: Option<BlockId>,
    /// 未点亮圣所门座（`base:sanctum_pedestal`）。
    pub sanctum_pedestal: Option<BlockId>,
    /// 已点亮圣所门座（`base:sanctum_pedestal_lit`）。
    pub sanctum_pedestal_lit: Option<BlockId>,
    /// 终境圣所传送门门面（`base:sanctum_portal`）。
    pub sanctum_portal: Option<BlockId>,
    /// 护盾晶柱（`base:sanctum_crystal`）。
    pub sanctum_crystal: Option<BlockId>,
    /// 归途星门门面（`base:return_portal`）。
    pub return_portal: Option<BlockId>,
}

impl MainlineBlocks {
    /// 从方块注册表按冻结名称无恐慌绑定；缺失的方块保持 `None`。
    pub fn from_registry(reg: &dyn BlockRegistry) -> Self {
        Self {
            ore_deep_crystal: reg.lookup("base:ore_deep_crystal"),
            rift_stone: reg.lookup("base:rift_stone"),
            cinder_portal: reg.lookup("base:cinder_portal"),
            sanctum_brick: reg.lookup("base:sanctum_brick"),
            sanctum_pedestal: reg.lookup("base:sanctum_pedestal"),
            sanctum_pedestal_lit: reg.lookup("base:sanctum_pedestal_lit"),
            sanctum_portal: reg.lookup("base:sanctum_portal"),
            sanctum_crystal: reg.lookup("base:sanctum_crystal"),
            return_portal: reg.lookup("base:return_portal"),
        }
    }

    /// 全部 9 个主线方块槽位是否都为空。
    pub const fn is_empty(&self) -> bool {
        self.ore_deep_crystal.is_none()
            && self.rift_stone.is_none()
            && self.cinder_portal.is_none()
            && self.sanctum_brick.is_none()
            && self.sanctum_pedestal.is_none()
            && self.sanctum_pedestal_lit.is_none()
            && self.sanctum_portal.is_none()
            && self.sanctum_crystal.is_none()
            && self.return_portal.is_none()
    }

    /// 返回裂隙岩编号；缺失时回退至冷却玄武岩。
    pub fn rift_stone_or(&self, p: &Palette) -> BlockId {
        self.rift_stone.unwrap_or(p.lava.basalt)
    }

    /// 返回圣所砖编号；缺失时回退至深层岩。
    pub fn sanctum_brick_or(&self, p: &Palette) -> BlockId {
        self.sanctum_brick.unwrap_or(p.decor.deep_stone)
    }

    /// 返回未点亮圣所门座编号；缺失时回退至火山玻璃。
    pub fn sanctum_pedestal_or(&self, p: &Palette) -> BlockId {
        self.sanctum_pedestal.unwrap_or(p.lava.glass)
    }
}

/// 主世界终境圣所结构锚点（使用 64 位 [`Coord`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SanctumAnchor {
    /// 锚点世界 X 坐标。
    pub x: Coord,
    /// 锚点世界 Y 坐标（默认 `24..=32`）。
    pub y: Coord,
    /// 锚点世界 Z 坐标。
    pub z: Coord,
}

impl SanctumAnchor {
    /// 构造指定坐标的圣所锚点。
    pub const fn new(x: Coord, y: Coord, z: Coord) -> Self {
        Self { x, y, z }
    }

    /// 由三元世界坐标数组构造圣所锚点。
    pub const fn from_array(pos: [Coord; 3]) -> Self {
        Self {
            x: pos[0],
            y: pos[1],
            z: pos[2],
        }
    }

    /// 转换为三元世界坐标数组。
    pub const fn to_array(self) -> [Coord; 3] {
        [self.x, self.y, self.z]
    }
}

/// 在主世界生成器上按需挂载深晶/裂隙岩阶段与终境圣所结构阶段。
///
/// 当 `blocks` 未注入对应方块且无圣所结构时保持原样，不插入任何阶段。
pub fn dress_overworld(gen: &mut WorldGen, blocks: MainlineBlocks, sanctum: Option<SanctumAnchor>) {
    if blocks.ore_deep_crystal.is_some() || blocks.rift_stone.is_some() {
        gen.insert_after("rare-ores", Box::new(MainlineOreStage::new(blocks)));
    }
    if let Some(anchor) = sanctum {
        if blocks.sanctum_brick.is_some() || blocks.sanctum_pedestal.is_some() {
            gen.stages
                .push(Box::new(MainlineSanctumStage::new(anchor, blocks)));
        }
    }
}
