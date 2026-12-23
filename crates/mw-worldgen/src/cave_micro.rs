//! 槽位 `6a` 近景微结构精修与只读环境特征位（滴水、热泉蒸汽、风洞低音）。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEE0..=0xEE3`），纯整数运算，
//! 无可选方块时通过 [`CaveBlocksV2`] 100% 平滑回退至基础方块。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_zones::ZoneParams;
use crate::decor::Flora;
use crate::generator::GenCtx;
use crate::hash::{below, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::v2_dispatch::{CaveBlocksV2, CavePass};

const MICRO_VERSION: u32 = 2;
/// 侧壁菌架放置盐值。
pub const SALT_MICRO_SHELF: u32 = 0xEE0;
/// 晶簇补光放置盐值。
pub const SALT_MICRO_CLUSTER: u32 = 0xEE1;
/// 垂挂藤根与钙华水帘盐值。
pub const SALT_MICRO_ROOT: u32 = 0xEE2;
/// 只读环境特征位盐值（滴水/蒸汽/风洞低音）。
pub const SALT_MICRO_AMBIENT: u32 = 0xEE3;

/// 只读环境特征位：滴水声与水滴粒子提示。
pub const AMBIENT_DRIP: u8 = 0x01;
/// 只读环境特征位：热泉蒸汽提示。
pub const AMBIENT_STEAM: u8 = 0x02;
/// 只读环境特征位：风洞低音提示。
pub const AMBIENT_WIND: u8 = 0x04;
const HORIZ4: [(i64, i64, i64); 4] = [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)];

/// 计算单个体素的只读环境特征位（滴水、蒸汽、风洞低音），供表现层消费。
pub fn ambient_flags(seed: i64, x: i64, y: i64, z: i64, kind: CaveKind, mask_flags: u8) -> u8 {
    if kind == CaveKind::Solid {
        return 0;
    }
    let h = hash3_versioned(MICRO_VERSION, seed, SALT_MICRO_AMBIENT, x, y, z);
    let damp = matches!(
        kind,
        CaveKind::A1Sinkhole | CaveKind::A2Travertine | CaveKind::A7Aquifer
    ) || mask_flags & CaveMask::FLAG_FLOODED != 0;
    let hot = kind == CaveKind::A9Geothermal
        || (kind == CaveKind::A6BasaltTube && mask_flags & CaveMask::FLAG_LAVA != 0);
    let drafty = matches!(
        kind,
        CaveKind::A1Sinkhole
            | CaveKind::A3CollapseDome
            | CaveKind::A4FaultRift
            | CaveKind::PortalCut
    );
    (u8::from(damp && below(h, 16) == 0) * AMBIENT_DRIP)
        | (u8::from(hot && below(h.rotate_left(16), 12) == 0) * AMBIENT_STEAM)
        | (u8::from(drafty && below(h.rotate_left(32), 20) == 0) * AMBIENT_WIND)
}

/// 采样整个区块 4096 格的只读环境特征位（索引布局与 [`CaveMask`] 相同）。
pub fn sample_chunk_ambient(seed: i64, origin: (i64, i64, i64), mask: &CaveMask) -> [u8; 4096] {
    let ((ox, oy, oz), mut out) = (origin, [0u8; 4096]);
    for ly in 0..SIZE as usize {
        for lz in 0..SIZE as usize {
            for lx in 0..SIZE as usize {
                let (x, y, z) = (ox + lx as i64, oy + ly as i64, oz + lz as i64);
                let idx = (ly << 8) | (lz << 4) | lx;
                out[idx] =
                    ambient_flags(seed, x, y, z, mask.kind(lx, ly, lz), mask.flags(lx, ly, lz));
            }
        }
    }
    out
}

fn roll(seed: i64, salt: u32, x: i64, y: i64, z: i64, n: u64) -> bool {
    below(hash3_versioned(MICRO_VERSION, seed, salt, x, y, z), n) == 0
}

fn solid_at(c: &dyn ChunkAccess, p: &Palette, x: i64, y: i64, z: i64) -> bool {
    c.get(x, y, z)
        .is_some_and(|b| b != p.air && b != p.water && b != p.lava.source)
}

#[rustfmt::skip]
fn pick_micro(
    seed: i64, p: &Palette, bl: &CaveBlocksV2, c: &dyn ChunkAccess,
    kind: CaveKind, (x, y, z): (i64, i64, i64),
) -> Option<BlockId> {
    let wall = HORIZ4.iter().any(|&(dx, dy, dz)| solid_at(c, p, x + dx, y + dy, z + dz));
    let ceil = solid_at(c, p, x, y + 1, z);
    let any = wall || ceil || solid_at(c, p, x, y - 1, z);
    match kind {
        CaveKind::A2Travertine if ceil && roll(seed, SALT_MICRO_ROOT, x, y, z, 20) => Some(bl.travertine_or(p)),
        CaveKind::A6BasaltTube if y.rem_euclid(6) == 3 && wall && roll(seed, SALT_MICRO_SHELF, x, y, z, 16) => Some(p.lava.basalt),
        CaveKind::A5FungalVault if wall && roll(seed, SALT_MICRO_SHELF, x, y, z, 16) => Some(bl.fungal_shelf_or(p)),
        CaveKind::A8Geode if any && roll(seed, SALT_MICRO_CLUSTER, x, y, z, 10) => Some(bl.crystal_cluster_or(p)),
        CaveKind::A3CollapseDome | CaveKind::A5FungalVault if ceil && roll(seed, SALT_MICRO_ROOT, x, y, z, 28) => Some(bl.cave_root_or(p)),
        CaveKind::A1Sinkhole | CaveKind::SpineEdge if ceil && roll(seed, SALT_MICRO_ROOT, x, y, z, 28) => Some(p.decor.flora(Flora::Vine)),
        _ => None,
    }
}

/// 槽位 `6a` 近景微结构精修子阶段：钙华水帘、古液位棱、A5 菌架、A8 晶簇补光与垂挂藤根。
#[derive(Clone, Copy, Debug, Default)]
pub struct CaveMicroPass;

impl CaveMicroPass {
    /// 创建默认的 `6a` 近景微结构精修子阶段。
    pub const fn new() -> Self {
        Self
    }
}
impl CavePass for CaveMicroPass {
    fn name(&self) -> &'static str {
        "cave-micro-6a"
    }

    fn apply_pass(
        &self,
        ctx: &GenCtx,
        _zone: ZoneParams,
        bl: &CaveBlocksV2,
        mask: &mut CaveMask,
        c: &mut dyn ChunkAccess,
    ) {
        let ((ox, oy, oz), p, skip) = (
            c.origin(),
            ctx.palette,
            CaveMask::FLAG_FLOODED | CaveMask::FLAG_LAVA,
        );
        for ly in 0..SIZE as usize {
            for lz in 0..SIZE as usize {
                for lx in 0..SIZE as usize {
                    let kind = mask.kind(lx, ly, lz);
                    if kind == CaveKind::Solid
                        || mask.is_protected(lx, ly, lz)
                        || mask.flags(lx, ly, lz) & skip != 0
                    {
                        continue;
                    }
                    let pos = (ox + lx as i64, oy + ly as i64, oz + lz as i64);
                    if c.get(pos.0, pos.1, pos.2) == Some(p.air) {
                        if let Some(id) = pick_micro(ctx.seed, p, bl, c, kind, pos) {
                            c.set(pos.0, pos.1, pos.2, id);
                        }
                    }
                }
            }
        }
    }
}
