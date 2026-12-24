#![forbid(unsafe_code)]
//! 火山口湖、交错六棱玄武岩海崖与底切悬挑海蚀柱（显式 `version = 2`、纯整数）。

use crate::access::{ChunkAccess, SIZE};
use crate::envelope::ColumnEnvelope;
use crate::hash::{below, hash2_versioned};
use crate::landforms::chunk_cell_range;
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;
mod seastack_in_cell_ops;
pub use seastack_in_cell_ops::apply;
pub use seastack_in_cell_ops::apply_with_blocks;
pub use seastack_in_cell_ops::seastack_in_cell;
pub use seastack_in_cell_ops::seastack_solid_at;

/// 火山锥网格单元边长。
pub const CELL_VOLCANO: i64 = 384;
/// 海蚀柱网格单元边长。
pub const CELL_STACK: i64 = 96;
/// 火山锥顶最大海拔钳制（避撞地形 `230` 顶）。
pub const MAX_VOLCANO_PEAK: i64 = 228;
/// `VolcanicCoast` 奇观重叠优先级（低于 `ExclusionMask` 与 `PortalCarve`）。
pub const PRIORITY_VOLCANIC_COAST: u8 = 100;
/// `CELL_VOLCANO = 384` 火山站点盐值。
pub const SALT_VOLCANO_SITE: u32 = 0xD50;
/// 火山半径、锥高、骤降与熔岩池（15%）盐值。
pub const SALT_VOLCANO_PARAM: u32 = 0xD51;
/// 外坡辐射沟谷噪声盐值（间距 32，幅 100）。
pub const SALT_VOLCANO_GULLY: u32 = 0xD52;
/// 海崖六棱柱顶高差（`1..=4`）盐值。
pub const SALT_BASALT_HEX: u32 = 0xD54;
/// `CELL_STACK = 96` 海蚀柱门控盐值。
pub const SALT_SEASTACK_CELL: u32 = 0xD56;
/// 海蚀柱高 `16..=38`、距岸 `8..=28`、底切 `1..=2` 参数盐值。
pub const SALT_SEASTACK_PARAM: u32 = 0xD57;

/// 单座破火山口火山锥几何。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volcano {
    /// 中心世界 `(cx, cz)`。
    pub center: (i64, i64),
    /// 外坡半径（`72..=116`）。
    pub r_out: i64,
    /// 火口缘半径（`18..=34`）。
    pub r_cr: i64,
    /// 火口缘海拔（`<= 228`）。
    pub rim_y: i64,
    /// 盆底海拔。
    pub floor_y: i64,
    /// 湖面或熔岩池液面海拔。
    pub fluid_y: i64,
    /// 是否为熔岩池（15%）。
    pub is_lava_pool: bool,
}

/// 单座底切悬挑海蚀柱几何。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeaStack {
    /// 中心世界 `(cx, cz)`。
    pub center: (i64, i64),
    /// 高出 `SEA_LEVEL` 的高度（`16..=38`）。
    pub height: i64,
    /// 底部内收格数（`1..=2`）。
    pub undercut: i64,
    /// 上部半径（`4..=6`）。
    pub r_top: i64,
    /// 凹槽半径（`r_top - undercut`）。
    pub r_base: i64,
    /// 海底海拔（`< SEA_LEVEL`）。
    pub bed_y: i64,
}

/// 构造 `version = 2` 的外坡辐射沟谷噪声层（间距 32，幅 100）。
pub const fn gully_layer() -> Layer {
    Layer::new_versioned(2, SALT_VOLCANO_GULLY, 32, 100)
}
/// 计算 `(x, z)` 处交错六棱柱顶高差（`1..=4`，`col_w = 4, col_h = 3`）。
pub fn hex_column_step(seed: i64, x: i64, z: i64) -> i64 {
    let row = z.div_euclid(3);
    let col = (x + row.rem_euclid(2) * 2).div_euclid(4);
    1 + below(hash2_versioned(2, seed, SALT_BASALT_HEX, col, row), 4) as i64
}
fn is_volc(ctx: &SurfaceCtx, x: i64, z: i64) -> bool {
    let p = ctx.provinces.sample(ctx.gen.seed, x, z);
    p.province == LandformProvince::VolcanicCoast && p.weight_q10 >= 128
}
fn d2(a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}
fn rnd(h: u64, rot: u32, span: u64, base: i64) -> i64 {
    base + below(h.rotate_left(rot), span) as i64
}
fn near_vols(ctx: &SurfaceCtx, ox: i64, oz: i64, sp: i64) -> Vec<Volcano> {
    let (x0, x1) = chunk_cell_range(ox, CELL_VOLCANO, 128 + sp);
    let (z0, z1) = chunk_cell_range(oz, CELL_VOLCANO, 128 + sp);
    let mut out = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            out.extend(volcano_in_cell(ctx, x, z));
        }
    }
    out
}

/// 计算单元 `(vcx, vcz)` 内的破火山口火山锥。
pub fn volcano_in_cell(ctx: &SurfaceCtx, vcx: i64, vcz: i64) -> Option<Volcano> {
    let s = ctx.gen.seed;
    let hs = hash2_versioned(2, s, SALT_VOLCANO_SITE, vcx, vcz);
    let (cx, cz) = (
        vcx * CELL_VOLCANO + rnd(hs, 0, 144, 120),
        vcz * CELL_VOLCANO + rnd(hs, 17, 144, 120),
    );
    let hp = hash2_versioned(2, s, SALT_VOLCANO_PARAM, vcx, vcz);
    let (r_out, r_cr) = (rnd(hp, 0, 45, 72), rnd(hp, 16, 17, 18));
    let (h_cone, drop) = (rnd(hp, 32, 41, 55), rnd(hp, 48, 21, 22));
    let base = ctx.gen.height.surface(s, cx, cz);
    let rim_y = (base + h_cone).min(MAX_VOLCANO_PEAK);
    if calm_weight(cx, cz) == 0
        || !is_volc(ctx, cx, cz)
        || ctx.exclusions.excludes_surface(cx, cz, r_out)
        || rim_y < drop + 16
        || rim_y - base < 24
    {
        return None;
    }
    let floor_y = (rim_y - drop).max(16);
    Some(Volcano {
        center: (cx, cz),
        r_out,
        r_cr,
        rim_y,
        floor_y,
        fluid_y: floor_y + (drop / 2).clamp(6, 16),
        is_lava_pool: below(hp.rotate_left(56), 100) < 15,
    })
}

/// 采样列 `(x, z)` 在指定火山锥下的 `(高度, 是否在火口内)`。
pub fn volcano_column(v: &Volcano, s: i64, x: i64, z: i64, base: i64) -> Option<(i64, bool)> {
    let (dx, dz) = (x - v.center.0, z - v.center.1);
    let r = (dx * dx + dz * dz).isqrt();
    if r > v.r_out {
        return None;
    }
    if r <= v.r_cr {
        let u = (r * 1024 / v.r_cr.max(1)).clamp(0, 1024);
        let y = v.floor_y + (v.rim_y - v.floor_y) * (u * u / 1024 * u / 1024) / 1024;
        return Some((y.min(MAX_VOLCANO_PEAK), true));
    }
    let t = ((v.r_out - r) * 1024 / (v.r_out - v.r_cr).max(1)).clamp(0, 1024);
    let g = gully_layer().sample(s, v.center.0 + dx * 64 / r, v.center.1 + dz * 64 / r);
    let gd = (if g < 0 { g * 8 } else { g * 3 }) / 100 * (t * (1024 - t) / 256) / 1024;
    let h = base + (v.rim_y - base) * (t * t / 1024) / 1024 + gd;
    Some((h.clamp(base.min(4), MAX_VOLCANO_PEAK), false))
}

/// 将破火山口盆底高度写入 [`ColumnEnvelope::carve_hint`]。
pub fn apply_volcano_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    if calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, 0) {
        return;
    }
    let base = ctx.gen.height.surface(ctx.gen.seed, x, z);
    for v in near_vols(ctx, x, z, 0) {
        if let Some((y, true)) = volcano_column(&v, ctx.gen.seed, x, z, base) {
            env.carve_hint = Some(env.carve_hint.map_or(y, |c| c.min(y)));
        }
    }
}
