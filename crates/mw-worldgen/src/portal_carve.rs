//! 六类地表-地下耦合入口（[`PortalSpec`]）的门控雕刻、口缘硬化与远景包络联动。
//!
//! 仅使用显式 `version = 2` 噪声/散列与纯整数运算，保持 `GENERATOR_VERSION = 1` 不变。
//! 空入口区块直接返回，零次 3D 采样；非解封列保留 `surface - 4` 洞顶保护。

use crate::access::{ChunkAccess, SIZE};
use crate::envelope::{column_envelope, ColumnEnvelope};
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};
use crate::portals::{PortalKind, PortalSource, PortalSpec};
use crate::surface_ctx::{ExclusionMask, StageV2, SurfaceCtx};
use crate::terrain::SEA_LEVEL;

const PORTAL_VERSION: u32 = 2;
/// 3D 壁面粗糙度噪声盐值（间距 8，振幅 100）。
pub const SALT_PORTAL_WALL_ROUGH: u32 = 0xF20;
/// 喉道底高抖动散列盐值。
pub const SALT_PORTAL_FLOOR_DROP: u32 = 0xF21;
const ROOF_MARGIN: i64 = 4;
const CLIFF_CAP: i64 = 6;
const RIM_PAD: i64 = 3;
const MIN_Y: i64 = 2;

fn h2(seed: i64, x: i64, z: i64) -> u64 {
    hash2_versioned(PORTAL_VERSION, seed, SALT_PORTAL_FLOOR_DROP, x, z)
}
fn fhalf(seed: i64, p: &PortalSpec) -> i64 {
    (16 + below(h2(seed, p.anchor.0 ^ 0x5A5A, p.anchor.2 ^ 0xA5A5), 21) as i64) / 2
}
fn fhit(seed: i64, p: &PortalSpec, al: i64, ac: i64, pad: i64) -> bool {
    let hw = (i64::from(p.radius).clamp(3, 6) / 2).max(1);
    let bend = al.div_euclid(4).rem_euclid(2) * 2 - 1;
    al.abs() <= fhalf(seed, p) + pad && (ac - bend).abs() <= hw + pad
}
fn axes(p: &PortalSpec, x: i64, z: i64) -> (i64, i64, i64, i64) {
    let (dx, dz, ux, uz) = (
        x - p.anchor.0,
        z - p.anchor.2,
        i64::from(p.dir_q8.0),
        i64::from(p.dir_q8.1),
    );
    (
        dx,
        dz,
        (dx * ux + dz * uz) / 256,
        (dx * -uz + dz * ux) / 256,
    )
}
fn unex(ex: &dyn ExclusionMask, seed: i64, p: &PortalSpec) -> bool {
    let r = i64::from(p.radius);
    let extra = match p.kind {
        PortalKind::ThermalFissure => fhalf(seed, p).max(r),
        PortalKind::CliffMouth => 12 + r,
        PortalKind::SeaCave => r + 4,
        _ => r,
    };
    !ex.excludes_surface(p.anchor.0, p.anchor.2, extra + RIM_PAD)
}

/// 包装 [`PortalSource`]，屏蔽与 [`ExclusionMask`] 相交的入口。
pub struct MaskedPortals<'a> {
    inner: &'a dyn PortalSource,
    ex: &'a dyn ExclusionMask,
}
impl<'a> MaskedPortals<'a> {
    /// 构造带地表避让过滤的入口来源包装器。
    pub fn new(inner: &'a dyn PortalSource, ex: &'a dyn ExclusionMask) -> Self {
        Self { inner, ex }
    }
}
impl PortalSource for MaskedPortals<'_> {
    fn portals_in(&self, ctx: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec> {
        let mut out = self.inner.portals_in(ctx, x0, z0, x1, z1);
        out.retain(|p| unex(self.ex, ctx.seed, p));
        out
    }
    fn roof_unlock_y(&self, ctx: &GenCtx, x: i64, z: i64) -> Option<i64> {
        if self.ex.excludes_surface(x, z, 0) {
            return None;
        }
        self.portals_in(ctx, x, z, x, z)
            .into_iter()
            .filter(|s| {
                (x - s.anchor.0).pow(2) + (z - s.anchor.2).pow(2) <= i64::from(s.radius).pow(2)
            })
            .map(|s| s.throat_bottom)
            .min()
    }
}

/// 枚举与水平包围盒及其口缘环相交、且不被 [`ExclusionMask`] 覆盖的入口。
pub fn portals_in_unexcluded(
    ctx: &SurfaceCtx,
    x0: i64,
    z0: i64,
    x1: i64,
    z1: i64,
) -> Vec<PortalSpec> {
    let mut out = ctx.portals.portals_in(
        ctx.gen,
        x0 - RIM_PAD,
        z0 - RIM_PAD,
        x1 + RIM_PAD,
        z1 + RIM_PAD,
    );
    out.retain(|p| unex(ctx.exclusions, ctx.gen.seed, p));
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    None,
    Air,
    Water,
    Seal,
    Vent,
}
fn in_rim(seed: i64, p: &PortalSpec, x: i64, z: i64) -> bool {
    let (dx, dz, al, ac) = axes(p, x, z);
    let r = i64::from(p.radius);
    match p.kind {
        PortalKind::ThermalFissure => fhit(seed, p, al, ac, RIM_PAD),
        PortalKind::CliffMouth => {
            (-RIM_PAD..=12 + r + RIM_PAD).contains(&al) && ac.abs() <= r + RIM_PAD
        }
        PortalKind::SeaCave => dx * dx + dz * dz <= (r + 4 + RIM_PAD).pow(2),
        _ => dx * dx + dz * dz <= (r + RIM_PAD).pow(2),
    }
}
fn in_stream(p: &PortalSpec, dx: i64, dz: i64, y: i64, top: i64, d: i64) -> bool {
    let sh = (top - y).clamp(0, d);
    let (sx, sz) = (
        dx - sh * i64::from(p.dir_q8.0) / 256,
        dz - sh * i64::from(p.dir_q8.1) / 256,
    );
    sx * sx + sz * sz <= i64::from(p.radius).pow(2)
}

fn classify(seed: i64, p: &PortalSpec, x: i64, y: i64, z: i64, surf: i64, n: i64) -> Act {
    let (dx, dz, al, ac) = axes(p, x, z);
    let r = i64::from(p.radius);
    let (top, bot) = (p.throat_top.min(surf), p.throat_bottom.max(MIN_Y));
    let d = (top - bot).max(1);
    let fy = bot + below(h2(seed, x ^ p.anchor.0, z ^ p.anchor.2), 3) as i64;
    let wet = |w: bool| if w { Act::Water } else { Act::Air };
    match p.kind {
        PortalKind::Sinkhole => {
            let rb = (r * 2 / 3).max(1);
            let eff = (rb + (r - rb) * (y - bot).clamp(0, d) / d + n).clamp(1, r);
            ((bot..=surf).contains(&y) && dx * dx + dz * dz <= eff * eff).then_some(Act::Air)
        }
        PortalKind::SinkingStream if y == fy - 1 && in_stream(p, dx, dz, fy, top, d) => {
            Some(Act::Seal)
        }
        PortalKind::SinkingStream
            if (fy..=surf).contains(&y) && in_stream(p, dx, dz, y, top, d) =>
        {
            Some(wet(y == fy && p.has_water))
        }
        PortalKind::ResurgenceSpring if ac.abs() <= r && (-r..=r).contains(&al) => {
            let lo = (SEA_LEVEL - 4).max(MIN_Y);
            let hi = (lo + r + 2).min(top.max(SEA_LEVEL + 2));
            (y == lo - 1).then_some(Act::Seal).or_else(|| {
                (lo..=hi)
                    .contains(&y)
                    .then(|| wet(p.has_water && y <= SEA_LEVEL.min(top - 1)))
            })
        }
        PortalKind::CliffMouth if (-r..=12 + r).contains(&al) => {
            let cap = if al > r { surf - CLIFF_CAP } else { surf };
            let dy = y - (bot + r).min(surf - CLIFF_CAP).max(bot);
            ((bot..=cap).contains(&y) && ac * ac + dy * dy <= (r + n).clamp(1, r).pow(2))
                .then_some(Act::Air)
        }
        PortalKind::SeaCave if ac.abs() <= r && al.abs() <= r + 4 => {
            let sb = p.throat_bottom.clamp(MIN_Y, SEA_LEVEL - 2);
            (sb..=(SEA_LEVEL + r + 2).max(sb + 4))
                .contains(&y)
                .then(|| wet(y <= SEA_LEVEL))
        }
        PortalKind::ThermalFissure if fhit(seed, p, al, ac, 0) => {
            (x == p.anchor.0 && z == p.anchor.2 && y == fy)
                .then_some(Act::Vent)
                .or_else(|| (fy..=surf).contains(&y).then_some(Act::Air))
        }
        _ => None,
    }
    .unwrap_or(Act::None)
}

/// 将未避让入口对单列远景包络的影响写入 `env`。
///
/// 仅 `Sinkhole(r >= 8)` 与满足条件的长 `ThermalFissure` 修正 `carve_hint`；
/// `CliffMouth`、`ResurgenceSpring` 与 `SinkingStream` 保持 `carve_hint` 不变；
/// `SeaCave` 在拱跨处写入 `bridge_span`。
pub fn apply_portal_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    if ctx.exclusions.excludes_surface(x, z, 0) {
        return;
    }
    let hint = |cur: &mut Option<i64>, h: i64| *cur = Some(cur.map_or(h, |c| c.min(h)));
    for p in portals_in_unexcluded(ctx, x, z, x, z) {
        let (dx, dz, al, ac) = axes(&p, x, z);
        let r = i64::from(p.radius);
        let in_r = dx * dx + dz * dz <= r * r;
        match p.kind {
            PortalKind::Sinkhole if p.drops_far_height && p.radius >= 8 && in_r => {
                hint(&mut env.carve_hint, p.throat_bottom + 8)
            }
            PortalKind::ThermalFissure
                if p.drops_far_height && p.radius >= 5 && fhit(ctx.gen.seed, &p, al, ac, 1) =>
            {
                hint(&mut env.carve_hint, p.throat_bottom + 6)
            }
            PortalKind::SeaCave if in_r => {
                let ab = (SEA_LEVEL + r + 3).max(p.throat_bottom.clamp(MIN_Y, SEA_LEVEL - 2) + 5);
                if ab <= env.base_top.0 && env.bridge_span.is_none() {
                    env.bridge_span = Some((ab, env.base_top.0, ctx.gen.palette.stone));
                }
            }
            _ => {}
        }
    }
}

/// 计算叠加入口包络影响后的单列远景高度包络。
pub fn column_envelope_with_portals(ctx: &SurfaceCtx, x: i64, z: i64) -> ColumnEnvelope {
    let mut env = column_envelope(ctx.gen, x, z);
    apply_portal_envelope(ctx, x, z, &mut env);
    env
}

fn harden(pal: &Palette, id: BlockId) -> Option<BlockId> {
    match id {
        b if b == pal.sand => Some(pal.decor.sandstone),
        b if b == pal.red_sand => Some(pal.decor.limestone),
        b if b == pal.gravel => Some(pal.stone),
        _ => None,
    }
}

/// 地表-地下六类耦合入口的门控雕刻阶段。
#[derive(Clone, Copy, Debug, Default)]
pub struct PortalCarveStage;

impl StageV2 for PortalCarveStage {
    fn name(&self) -> &'static str {
        "portal_carve"
    }
    fn apply_v2(&self, ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let ps = portals_in_unexcluded(ctx, ox, oz, ox + SIZE - 1, oz + SIZE - 1);
        if ps.is_empty() {
            return;
        }
        let (pal, seed) = (ctx.gen.palette, ctx.gen.seed);
        let rough = Layer::new_versioned(PORTAL_VERSION, SALT_PORTAL_WALL_ROUGH, 8, 100)
            .block3(seed, [ox, oy, oz]);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                if ctx.exclusions.excludes_surface(x, z, 0) {
                    continue;
                }
                let surf = ctx.gen.height.surface(seed, x, z);
                let (y0, y1) = (oy.max(MIN_Y), surf.min(oy + SIZE - 1));
                let unlock = ctx.portals.roof_unlock_y(ctx.gen, x, z);
                let min_y = unlock.unwrap_or(MIN_Y).max(MIN_Y);
                let max_y = unlock.map_or((surf - ROOF_MARGIN).min(y1), |_| y1);
                let col = rough.column(x, z);
                let rim = ps.iter().any(|p| in_rim(seed, p, x, z));
                for y in y0..=y1 {
                    let Some(cur) = chunk.get(x, y, z).filter(|&b| b != pal.bedrock) else {
                        continue;
                    };
                    let pick = |p: &PortalSpec| {
                        let a = classify(seed, p, x, y, z, surf, col.at(y) / 100);
                        (a != Act::None && (a == Act::Seal || (y >= min_y && y <= max_y)))
                            .then_some(a)
                    };
                    let act = (y >= (min_y - 1).max(MIN_Y))
                        .then(|| ps.iter().find_map(pick))
                        .flatten()
                        .unwrap_or(Act::None);
                    let next = match act {
                        Act::Seal => Some(pal.stone),
                        Act::Vent if cur != pal.air => Some(pal.markers.gas_vent),
                        Act::Water => Some(pal.water),
                        Act::Air if cur != pal.air => Some(pal.air),
                        _ if rim => harden(pal, cur),
                        _ => None,
                    };
                    if let Some(id) = next {
                        chunk.set(x, y, z, id);
                    }
                }
            }
        }
    }
}
