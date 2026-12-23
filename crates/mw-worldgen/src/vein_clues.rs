//! 四尺度地表征兆放置阶段（`version = 2`，预留盐段 `0xEB0..=0xEBF`）。
//!
//! 遵循“烟比火大、零假铁帽”原则：全部征兆仅由真实 [`VeinDescriptor`] 派生并受
//! 锚点/包围盒距离上界约束；仅修改暴露地表与河床表层，不碰空气、水、基岩、矿体与树木。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::palette::{BlockId, Palette};
use crate::province::{LayeredProvinces, ProvinceSource};
use crate::terrain::{HeightSource, SEA_LEVEL};
use crate::vein_layout::veins_intersecting;
use crate::vein_types::{Vec3i, VeinAabb, VeinArchetype, VeinDescriptor, VEIN_VERSION};

/// 预留盐段 `0xEB0..=0xEBF`（远景晕/铁帽/岩屑/闪砂/指示植物/起步区）。
pub const SALT_CLUE_HALO: u32 = 0xEB0;
pub const SALT_CLUE_GOSSAN: u32 = 0xEB1;
pub const SALT_CLUE_TALUS: u32 = 0xEB2;
pub const SALT_CLUE_PLACER: u32 = 0xEB3;
pub const SALT_CLUE_FLORA: u32 = 0xEB4;
pub const SALT_CLUE_STARTER: u32 = 0xEB5;

/// 地表征兆阶段名与核心几何阈值常量。
pub const VEIN_CLUE_STAGE_NAME: &str = "vein-clues-v2";
pub const SHALLOW_CLUE_PERCENT: u64 = 80;
pub const SHALLOW_MID_MAX_DEPTH: i64 = 48;
pub const MAX_HALO_RADIUS: i64 = 32;
pub const MAX_GOSSAN_OFFSET: i64 = 8;
pub const MAX_TALUS_RADIUS: i64 = 14;

/// 四尺度地表征兆分类。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClueScale {
    AlterationHalo = 0,
    IndicatorFlora = 1,
    GossanOutcrop = 2,
    TalusGradient = 3,
    RiverbedSparkle = 4,
}

/// 单条矿脉的只读地表线索规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VeinClueSpec {
    pub vein_id: u64,
    pub archetype: VeinArchetype,
    pub gossan_xz: (i64, i64),
    pub halo_radius: i64,
    pub visible: bool,
    pub main_ore: BlockId,
}

/// 判断矿脉是否属于浅/中层。
pub fn is_shallow_or_mid(desc: &VeinDescriptor, height: &dyn HeightSource, seed: i64) -> bool {
    let sy = height.surface(seed, desc.anchor.x, desc.anchor.z);
    sy - desc.anchor.y <= SHALLOW_MID_MAX_DEPTH || desc.aabb.max.y >= sy - 36
}

/// 计算单条矿脉的只读地表线索规格（零假线索）。
pub fn clue_spec(seed: i64, desc: &VeinDescriptor, height: &dyn HeightSource) -> VeinClueSpec {
    let a = desc.anchor;
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_CLUE_GOSSAN, a.x, a.z);
    let visible = is_shallow_or_mid(desc, height, seed)
        && (desc.archetype == VeinArchetype::AlluvialPlacer
            || below(h, 100) < SHALLOW_CLUE_PERCENT);
    let (sx, sz) = (
        desc.aabb.max.x - desc.aabb.min.x,
        desc.aabb.max.z - desc.aabb.min.z,
    );
    let halo_radius = ((sx.max(sz) / 2).max(4) * 2 + 4).clamp(12, MAX_HALO_RADIUS);
    let gx = (a.x + below(h.rotate_left(16), 7) as i64 - 3).clamp(desc.aabb.min.x, desc.aabb.max.x);
    let gz = (a.z + below(h.rotate_left(32), 7) as i64 - 3).clamp(desc.aabb.min.z, desc.aabb.max.z);
    VeinClueSpec {
        vein_id: desc.id,
        archetype: desc.archetype,
        gossan_xz: (gx, gz),
        halo_radius,
        visible,
        main_ore: desc.main_ore,
    }
}

/// 核对线索坐标是否归属给定真实矿脉（零假铁帽断言）。
pub const fn clue_matches_vein(desc: &VeinDescriptor, x: i64, z: i64) -> bool {
    x >= desc.aabb.min.x.saturating_sub(MAX_GOSSAN_OFFSET)
        && x <= desc.aabb.max.x.saturating_add(MAX_GOSSAN_OFFSET)
        && z >= desc.aabb.min.z.saturating_sub(MAX_GOSSAN_OFFSET)
        && z <= desc.aabb.max.z.saturating_add(MAX_GOSSAN_OFFSET)
}

/// 岩屑坡在距露头整数距离 `dist` 处的生成概率（千分比），随距离严格单调递减。
pub const fn talus_density_permille(dist: i64) -> u64 {
    if dist < 0 || dist > MAX_TALUS_RADIUS {
        0
    } else {
        ((MAX_TALUS_RADIUS - dist + 1) as u64) * 50
    }
}

pub(crate) fn d2(ax: i64, az: i64, bx: i64, bz: i64) -> i128 {
    let (dx, dz) = (i128::from(ax - bx), i128::from(az - bz));
    dx * dx + dz * dz
}

/// 查询与水平区块范围相交的可见线索规格。
pub fn query_chunk_clues(
    ctx: &GenCtx,
    provinces: &dyn ProvinceSource,
    ox: i64,
    oz: i64,
) -> Vec<(VeinDescriptor, VeinClueSpec)> {
    let pad = MAX_HALO_RADIUS;
    let bounds = VeinAabb::new(
        Vec3i::new(ox.saturating_sub(pad), i64::MIN / 4, oz.saturating_sub(pad)),
        Vec3i::new(
            ox.saturating_add(SIZE - 1 + pad),
            i64::MAX / 4,
            oz.saturating_add(SIZE - 1 + pad),
        ),
    );
    veins_intersecting(
        ctx.seed,
        bounds,
        ctx.height,
        ctx.climate,
        provinces,
        ctx.palette,
    )
    .into_iter()
    .filter_map(|v| {
        let s = clue_spec(ctx.seed, &v, ctx.height);
        s.visible.then_some((v, s))
    })
    .collect()
}

fn replaceable(p: &Palette, b: BlockId) -> bool {
    b != p.air
        && b != p.water
        && b != p.lava.source
        && b != p.bedrock
        && !p.is_tree(b)
        && !p.decor.is_flora(b)
        && !p.ore.contains(&b)
        && !p.root.contains(&b)
}

fn pick_clue_block(
    seed: i64,
    p: &Palette,
    spec: &VeinClueSpec,
    x: i64,
    sy: i64,
    z: i64,
) -> Option<BlockId> {
    let dist2 = d2(x, z, spec.gossan_xz.0, spec.gossan_xz.1);
    let halo_r = i128::from(spec.halo_radius);
    if dist2 > halo_r * halo_r {
        return None;
    }
    let dist = dist2.isqrt() as i64;
    if sy <= SEA_LEVEL && sy > 1 {
        if spec.archetype == VeinArchetype::AlluvialPlacer && dist <= 10 {
            let h = hash3_versioned(VEIN_VERSION, seed, SALT_CLUE_PLACER, x, sy, z);
            if below(h, 100) < 28 {
                return Some(if below(h.rotate_left(16), 4) == 0 {
                    spec.main_ore
                } else {
                    p.gravel
                });
            }
        }
        return None;
    }
    let gossan = p.extended_ores.gossan_or(p);
    if dist <= 3 {
        let h = hash3_versioned(VEIN_VERSION, seed, SALT_CLUE_GOSSAN, x, sy, z);
        if dist <= 1 || below(h, 100) < 65 {
            return Some(if dist == 0 { spec.main_ore } else { gossan });
        }
    }
    if dist <= MAX_TALUS_RADIUS {
        let h = hash3_versioned(VEIN_VERSION, seed, SALT_CLUE_TALUS, x, sy, z);
        if below(h, 1000) < talus_density_permille(dist) {
            return Some(if below(h.rotate_left(24), 6) == 0 {
                gossan
            } else {
                p.gravel
            });
        }
    }
    let h = hash3_versioned(VEIN_VERSION, seed, SALT_CLUE_HALO, x, sy, z);
    let pct = if dist * 2 < spec.halo_radius { 32 } else { 14 };
    (below(h, 100) < pct).then(|| match below(h.rotate_left(12), 3) {
        0 => gossan,
        1 => p.decor.sandstone,
        _ => p.red_sand,
    })
}

/// 四尺度地表征兆阶段（挂载于 `version = 2` 的 `decor` 之后）。
#[derive(Clone, Debug, Default)]
pub struct VeinClueStage {
    provinces: LayeredProvinces,
}

impl VeinClueStage {
    /// 创建默认的 `v2` 地表征兆阶段。
    pub fn new() -> Self {
        Self::default()
    }
}

impl Stage for VeinClueStage {
    fn name(&self) -> &'static str {
        VEIN_CLUE_STAGE_NAME
    }
    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let clues = query_chunk_clues(ctx, &self.provinces, ox, oz);
        if clues.is_empty() {
            return;
        }
        for (lx, lz) in (0..SIZE).flat_map(|z| (0..SIZE).map(move |x| (x, z))) {
            let (x, z) = (ox + lx, oz + lz);
            let sy = ctx.height.surface(ctx.seed, x, z);
            if !(oy..oy + SIZE).contains(&sy) || sy <= 1 {
                continue;
            }
            if !chunk
                .get(x, sy, z)
                .is_some_and(|b| replaceable(ctx.palette, b))
            {
                continue;
            }
            let best = clues
                .iter()
                .filter_map(|(_, spec)| {
                    let dd = d2(x, z, spec.gossan_xz.0, spec.gossan_xz.1);
                    pick_clue_block(ctx.seed, ctx.palette, spec, x, sy, z).map(|id| (dd, id))
                })
                .min_by_key(|(dd, _)| *dd);
            if let Some((_, id)) = best {
                chunk.set(x, sy, z, id);
            }
        }
    }
}
