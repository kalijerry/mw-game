//! 区块级 4 KiB 洞穴掩码缓存（`16 × 16 × 16`，1 字节/格）。
//!
//! 由洞穴阶段一次性生成并在同一区块流程内传给零散矿点、稀有矿团、洞穴植物与后期溶洞阶段复用，
//! 消除各阶段重复调用 [`CaveStage::is_cave`] 的开销。生命周期严格局限于单区块生成栈内。

use crate::access::SIZE;
use crate::caves::CaveStage;
use std::sync::OnceLock;

/// 单个区块的体素总数（`16 × 16 × 16 = 4096`）。
pub const VOLUME: usize = (SIZE * SIZE * SIZE) as usize;

/// 单格洞穴分类（1 字节枚举）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaveKind {
    /// 非洞穴（实心）。
    #[default]
    Solid = 0,
    /// 细长隧道。
    Tunnel = 1,
    /// 深层大空腔。
    Cavern = 2,
    /// 深层裂谷。
    Ravine = 3,
}

/// 区块内 `16 × 16 × 16` 的洞穴掩码（严格 4 KiB）。
#[repr(transparent)]
#[derive(Clone, Debug)]
pub struct CaveMask {
    cells: [CaveKind; VOLUME],
}

impl Default for CaveMask {
    fn default() -> Self {
        Self {
            cells: [CaveKind::Solid; VOLUME],
        }
    }
}

impl CaveMask {
    /// 局部坐标 `(lx, ly, lz)` 对应的数组下标（`0..4096`）。
    #[inline]
    fn idx(lx: usize, ly: usize, lz: usize) -> usize {
        (lz * SIZE as usize + lx) * SIZE as usize + ly
    }

    /// 按局部坐标写入洞穴分类。
    #[inline]
    pub fn set_local(&mut self, lx: usize, ly: usize, lz: usize, kind: CaveKind) {
        self.cells[Self::idx(lx, ly, lz)] = kind;
    }

    /// 按局部坐标读取洞穴分类。
    #[inline]
    pub fn get_local(&self, lx: usize, ly: usize, lz: usize) -> CaveKind {
        self.cells[Self::idx(lx, ly, lz)]
    }

    /// 按局部坐标判断是否为洞穴。
    #[inline]
    pub fn is_cave_local(&self, lx: usize, ly: usize, lz: usize) -> bool {
        self.get_local(lx, ly, lz) != CaveKind::Solid
    }

    /// 按世界坐标与区块最小角查询分类；越界返回 `None`。
    #[inline]
    pub fn get_at(&self, origin: (i64, i64, i64), x: i64, y: i64, z: i64) -> Option<CaveKind> {
        let (dx, dy, dz) = (x - origin.0, y - origin.1, z - origin.2);
        if (0..SIZE).contains(&dx) && (0..SIZE).contains(&dy) && (0..SIZE).contains(&dz) {
            Some(self.get_local(dx as usize, dy as usize, dz as usize))
        } else {
            None
        }
    }

    /// 按世界坐标与区块最小角判断是否为洞穴；越界返回 `None`。
    #[inline]
    pub fn is_cave_at(&self, origin: (i64, i64, i64), x: i64, y: i64, z: i64) -> Option<bool> {
        self.get_at(origin, x, y, z).map(|k| k != CaveKind::Solid)
    }

    /// 使用三维噪声块一次性填充整块洞穴掩码，判定与 [`CaveStage::is_cave`] 逐格一致。
    pub fn build(cave: &CaveStage, seed: i64, origin: (i64, i64, i64)) -> Box<Self> {
        let mut mask = Box::new(Self::default());
        cave.fill_mask(seed, origin, &mut mask);
        mask
    }
}

/// 挂在单区块 [`crate::GenCtx`] 上的懒初始化 4 KiB 洞穴掩码槽位。
pub struct ChunkCaveMask {
    origin: (i64, i64, i64),
    mask: OnceLock<Box<CaveMask>>,
}

impl ChunkCaveMask {
    /// 为指定区块最小角创建空槽位（尚未分配 4 KiB）。
    pub fn new(origin: (i64, i64, i64)) -> Self {
        Self {
            origin,
            mask: OnceLock::new(),
        }
    }

    /// 返回对应的区块最小角。
    #[inline]
    pub fn origin(&self) -> (i64, i64, i64) {
        self.origin
    }

    /// 是否已经由上游阶段填充完成。
    #[inline]
    pub fn is_populated(&self) -> bool {
        self.mask.get().is_some()
    }

    /// 获取或填充默认洞穴掩码。仅在 `cave` 等于默认参数时写入共享槽位。
    pub fn get_or_build(&self, cave: &CaveStage, seed: i64) -> &CaveMask {
        self.mask
            .get_or_init(|| CaveMask::build(cave, seed, self.origin))
    }

    /// 查询某世界坐标是否为洞穴：区块内命中 4 KiB 缓存，越界时回退到 `cave.is_cave`。
    /// 仅在已填充或 `cave` 等于默认参数时走缓存。
    #[inline]
    pub fn is_cave_or_fallback(&self, cave: &CaveStage, seed: i64, x: i64, y: i64, z: i64) -> bool {
        if let Some(mask) = self.mask.get() {
            if let Some(hit) = mask.is_cave_at(self.origin, x, y, z) {
                return hit;
            }
        }
        cave.is_cave(seed, x, y, z)
    }

    /// 只查已填充的缓存；未填充或越界返回 `None`。
    #[inline]
    pub fn try_get(&self, x: i64, y: i64, z: i64) -> Option<CaveKind> {
        self.mask.get()?.get_at(self.origin, x, y, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cave_mask_is_exactly_4kib_and_matches_is_cave() {
        assert_eq!(std::mem::size_of::<CaveKind>(), 1);
        assert_eq!(std::mem::size_of::<CaveMask>(), 4096);

        let cave = CaveStage::default();
        for origin in [(0, 16, 0), (-16, 0, 32), (48, 32, -48)] {
            let mask = CaveMask::build(&cave, 42, origin);
            for dz in 0..SIZE {
                for dx in 0..SIZE {
                    for dy in 0..SIZE {
                        let (x, y, z) = (origin.0 + dx, origin.1 + dy, origin.2 + dz);
                        assert_eq!(
                            mask.is_cave_at(origin, x, y, z),
                            Some(cave.is_cave(42, x, y, z)),
                            "mismatch at ({x}, {y}, {z})"
                        );
                    }
                }
            }
            assert_eq!(
                mask.is_cave_at(origin, origin.0 - 1, origin.1, origin.2),
                None
            );
        }
    }
}
