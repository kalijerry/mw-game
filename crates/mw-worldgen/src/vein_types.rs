//! 三维矿脉骨架核心数据类型、`0xE70..=0xE7F` 盐常量与查询契约。
//!
//! 全部常量显式绑定 `version = 2`（决策 0014 D1/D2），与 `v1` 矿床 `0x301..=0x307` 完全隔离。

use crate::palette::BlockId;

/// 矿脉骨架引擎显式绑定的生成器版本（决策 0014 D1）。
pub const VEIN_VERSION: u32 = 2;
/// 矿脉网格出现门控盐值。
pub const SALT_VEIN_GATE: u32 = 0xE70;
/// 矿脉锚点 X 偏移盐值。
pub const SALT_VEIN_POS_X: u32 = 0xE71;
/// 矿脉锚点 Y 坐标盐值。
pub const SALT_VEIN_POS_Y: u32 = 0xE72;
/// 矿脉锚点 Z 偏移盐值。
pub const SALT_VEIN_POS_Z: u32 = 0xE73;
/// 矿脉形态原型抽取盐值。
pub const SALT_VEIN_ARCHETYPE: u32 = 0xE74;
/// 矿脉主矿种抽取盐值。
pub const SALT_VEIN_ORE: u32 = 0xE75;
/// 矿脉走向/倾角/方位角盐值。
pub const SALT_VEIN_AXIS: u32 = 0xE76;
/// 矿脉长度/宽度/厚度/深度尺寸盐值。
pub const SALT_VEIN_SIZE: u32 = 0xE77;
/// 分叉矿筋计数、挂点与回连盐值。
pub const SALT_VEIN_BRANCH: u32 = 0xE78;
/// 沿程束胀-束缩相位盐值。
pub const SALT_VEIN_PINCH: u32 = 0xE79;
/// 3D 域扭曲扰动盐值。
pub const SALT_VEIN_WARP: u32 = 0xE7A;
/// 3D 格点夹石噪声盐值。
pub const SALT_VEIN_INCLUSION: u32 = 0xE7B;
/// 层状矿床断层错断参数盐值。
pub const SALT_VEIN_STRATA_FAULT: u32 = 0xE7C;
/// 矿根定位盐值。
pub const SALT_VEIN_ROOT: u32 = 0xE7D;

/// 三维矿脉几何原型（首轮实现 5 类核心原型，预留 2 类供 S05 扩展）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VeinArchetype {
    /// 层状沉积矿层（宽薄板带，支持断层错断）。
    Stratiform = 0,
    /// 断层分支脉（陡倾主脉 + 尖灭/回连分叉矿筋）。
    FaultLode = 1,
    /// 斑岩穹顶（倒圆锥/穹顶距离场）。
    PorphyryDome = 2,
    /// 河床冲积砂矿（浅层蛇形带，无矿根）。
    AlluvialPlacer = 3,
    /// 岩浆筒/透镜体（陡直柱体）。
    MagmaticPipe = 4,
    /// 预留：洞穴特化矿囊（供 S05 填充）。
    SpecialtyPocket = 5,
    /// 预留：热液烟囱细脉（供 S05 填充）。
    ThermalChimney = 6,
}

impl VeinArchetype {
    /// 核心五类原型列表。
    pub const CORE: [Self; 5] = [
        Self::Stratiform,
        Self::FaultLode,
        Self::PorphyryDome,
        Self::AlluvialPlacer,
        Self::MagmaticPipe,
    ];
}

/// 64 位整数世界三维点（兼容 `mw-coord` `wide` 坐标）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Vec3i {
    /// 世界 X/Y/Z 坐标。
    pub x: i64,
    /// 世界 Y 坐标。
    pub y: i64,
    /// 世界 Z 坐标。
    pub z: i64,
}

impl Vec3i {
    /// 构造三维整数点。
    pub const fn new(x: i64, y: i64, z: i64) -> Self {
        Self { x, y, z }
    }
}

/// 闭区间整数轴对齐包围盒，用于区块级候选矿脉裁剪。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VeinAabb {
    /// 最小角（含）。
    pub min: Vec3i,
    /// 最大角（含）。
    pub max: Vec3i,
}

impl VeinAabb {
    /// 由最小角与最大角构造包围盒。
    pub const fn new(min: Vec3i, max: Vec3i) -> Self {
        Self { min, max }
    }

    /// 构造单个区块的闭区间包围盒。
    pub const fn from_chunk_origin(ox: i64, oy: i64, oz: i64, size: i64) -> Self {
        let d = size - 1;
        Self::new(
            Vec3i::new(ox, oy, oz),
            Vec3i::new(
                ox.saturating_add(d),
                oy.saturating_add(d),
                oz.saturating_add(d),
            ),
        )
    }

    /// 判断两个闭区间包围盒是否相交。
    pub const fn intersects(&self, o: &Self) -> bool {
        self.min.x <= o.max.x
            && self.max.x >= o.min.x
            && self.min.y <= o.max.y
            && self.max.y >= o.min.y
            && self.min.z <= o.max.z
            && self.max.z >= o.min.z
    }

    /// 判断点是否落在包围盒内（含边界）。
    pub const fn contains(&self, p: Vec3i) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }

    /// 向外扩展指定整数格数（饱和算术防溢出）。
    pub const fn expand(&self, pad: i64) -> Self {
        Self::new(
            Vec3i::new(
                self.min.x.saturating_sub(pad),
                self.min.y.saturating_sub(pad),
                self.min.z.saturating_sub(pad),
            ),
            Vec3i::new(
                self.max.x.saturating_add(pad),
                self.max.y.saturating_add(pad),
                self.max.z.saturating_add(pad),
            ),
        )
    }
}

/// 矿脉区域锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VeinAnchor {
    /// 世界锚点坐标。
    pub pos: Vec3i,
    /// 所属矿脉网格单元 `(gx, gz)`。
    pub cell: (i64, i64),
    /// 矿脉几何原型。
    pub archetype: VeinArchetype,
}

/// 单段变半径纯整数胶囊体（半径与振幅均使用 `Q10 = 1024` 定点格）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VeinCapsule {
    /// 线段起终点。
    pub a: Vec3i,
    /// 线段终点。
    pub b: Vec3i,
    /// 起终点半径（`1024 = 1.0` 格；尖灭矿筋终点为 `0`）。
    pub r_a_q10: i64,
    /// 终点半径（`1024 = 1.0` 格）。
    pub r_b_q10: i64,
    /// 是否为 1 格宽分叉矿筋。
    pub is_stringer: bool,
    /// 沿程束胀-束缩振幅、半周期数与初始相位。
    pub pinch_amp_q10: i64,
    /// 沿程束胀-束缩半周期数（`0` 表示不调制）。
    pub pinch_cycles: i64,
    /// 初始相位偏移（`0..=1023`）。
    pub pinch_phase: i64,
}

/// 一条矿脉的完整确定性骨架描述符。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VeinDescriptor {
    /// 稳定矿脉编号。
    pub id: u64,
    /// 几何原型。
    pub archetype: VeinArchetype,
    /// 锚点坐标。
    pub anchor: Vec3i,
    /// 主矿方块编号。
    pub main_ore: BlockId,
    /// 可选矿根位置与方块编号。
    pub root: Option<(Vec3i, BlockId)>,
    /// 预先外扩后的整数包围盒。
    pub aabb: VeinAabb,
    /// 分段胶囊列表（通常 1–24 段）。
    pub capsules: Vec<VeinCapsule>,
    /// 各向异性距离缩放（`Q10 = 1024` 为等比）。
    pub scale_q10: [i64; 3],
    /// 层状矿床断层错距（`0` 表示无错断）。
    pub fault_shift_y: i64,
    /// 层状矿床断层面 X 坐标。
    pub fault_plane_x: i64,
}

/// 单个体素命中的矿脉结构信息（供 S04/S05/S06 复用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VeinHit {
    /// 命中矿脉编号。
    pub vein_id: u64,
    /// 命中矿脉原型。
    pub archetype: VeinArchetype,
    /// 归一化距离比值（`0..=1024`）。
    pub ratio_q10: i64,
    /// 是否落在分叉矿筋上。
    pub is_stringer: bool,
    /// 主矿方块编号。
    pub main_ore: BlockId,
    /// 是否为矿根格。
    pub is_root: bool,
}

/// 区块查询辅助结构，封装预筛选后的候选矿脉切片。
#[derive(Clone, Debug)]
pub struct VeinCellQuery {
    /// 查询包围盒。
    pub bounds: VeinAabb,
    /// 与 `bounds` 相交的候选矿脉列表。
    pub veins: Vec<VeinDescriptor>,
}
