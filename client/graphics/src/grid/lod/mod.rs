//! 两层环形窗口。每个远距槽仍对应一个区块，移动时只换出窗口边缘。
//! 近景下方也保留粗砖，细槽交接和重填期间始终有可读的遮挡。
use super::{bricks, reflection_bricks, VoxelGrid, CELL_BYTES, SLOTS, SLOT_BYTES, SPAN};
use crate::caps::Level;
use wgpu::Device;

mod coarse;
pub(super) use coarse::Coarse;
#[cfg(test)]
mod tests;

/// 每个区块装 64 个 4³ 砖的材质编号（各 16 位）和 2³ 子砖占用（各 8 位）。
const WORDS: usize = 48;

/// 以区块数计。远距窗口边长为零表示只用近景。各边均为二的幂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridRange {
    /// 逐格记录的窗口大小。
    pub fine: [u32; 3],
    /// 粗砖窗口每边的区块数。
    pub outer: u32,
}

impl GridRange {
    pub(super) const STANDARD: Self = Self {
        fine: [SPAN[0] as u32, SPAN[1] as u32, SPAN[2] as u32],
        outer: 0,
    };

    // 必须与 voxel_lod.wgsl 的窗口解码一致。旧窗口和五种新窗口的槽位总数各不相同。
    fn of(level: Level) -> Self {
        let (fine, outer) = match level {
            Level::Off => return Self::STANDARD,
            Level::Low => ([4; 3], 16),
            Level::Medium => ([8, 4, 8], 16),
            Level::High => ([8; 3], 32),
            Level::Top => ([16, 8, 16], 32),
            Level::Cinema => ([16; 3], 64),
        };
        Self { fine, outer }
    }

    // 原来的试占已经包括标准网格。只追加超出部分，按两组细砖都开启来预留。
    pub(crate) fn extra_bytes(level: Level) -> u64 {
        if !level.on() {
            return 0;
        }
        let range = Self::of(level);
        let next = range.bytes(true, true) + range.count() as u64 * SLOT_BYTES;
        next.saturating_sub(SLOTS * (CELL_BYTES + SLOT_BYTES))
    }

    pub(super) fn supported(device: &Device, level: Level) -> Self {
        let limits = device.limits();
        let bound = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size);
        let sparse = bricks::sparse_bricks_enabled(device);
        let reflect = reflection_bricks::reflection_bricks_enabled(device);
        Level::ALL
            .into_iter()
            .rev()
            .filter(|&l| l <= level)
            .map(Self::of)
            .find(|r| r.bytes(sparse, reflect) <= bound && r.count() as u64 * SLOT_BYTES <= bound)
            .unwrap_or(Self::STANDARD)
    }

    pub(super) fn near(self) -> usize {
        self.fine.into_iter().product::<u32>() as usize
    }

    fn far(self) -> usize {
        self.outer.pow(3) as usize
    }

    pub(super) fn count(self) -> usize {
        self.near() + self.far()
    }

    pub(super) fn bytes(self, sparse: bool, reflect: bool) -> u64 {
        let stride = CELL_BYTES
            + if sparse { bricks::BYTES / SLOTS } else { 0 }
            + if reflect {
                reflection_bricks::BYTES / SLOTS
            } else {
                0
            };
        stride * self.near() as u64 + (self.far() * WORDS * 4) as u64
    }

    pub(super) fn index(self, local: [i32; 3]) -> usize {
        index(local, self.fine)
    }

    fn distant(self, local: [i32; 3]) -> usize {
        index(local, [self.outer; 3])
    }
}

// 只处理减过渲染原点的显卡局部坐标。按位取低位等同于欧几里得余数。
fn index(local: [i32; 3], span: [u32; 3]) -> usize {
    let [x, y, z] = [0, 1, 2].map(|i| local[i] as u32 & (span[i] - 1));
    (x + (z + y * span[2]) * span[0]) as usize
}

impl VoxelGrid {
    /// 已按单个缓冲上限降级的实际窗口。
    pub fn range(&self) -> GridRange {
        self.range
    }
}
