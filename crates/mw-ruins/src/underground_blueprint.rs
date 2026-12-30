//! 地下与考古遗迹（废弃矿井、地牢、铜石试炼密室、古道遗址）的确定性体素蓝图块表。
//!
//! 复用 [`UndergroundSiteKind`]、[`UndergroundSiteAnchor`] 与 [`underground_site_bbox`]，
//! 按 64 位 [`Coord`] 与 4 向顺时针旋转生成相对方块清单，保证全部方块落在包围盒内，
//! 且按 16×16 区块切分的并集与整块生成完全一致。

pub use crate::surface_blueprint::{rotate_local_xz, BLUEPRINT_CHUNK_SIZE};
use crate::underground_sites::{underground_site_bbox, UndergroundSiteAnchor, UndergroundSiteKind};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

/// 地下蓝图方块在结构中的语义角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UndergroundRole {
    Foundation,
    Shell,
    SpawnerAnchor,
    LootChest,
    Vault,
    SuspiciousNode,
    Detail,
}

/// 一个已完成旋转与世界坐标映射的确定性地下蓝图方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UndergroundBlueprintBlock {
    pub x: Coord,
    pub y: Coord,
    pub z: Coord,
    pub block_id: &'static str,
    pub role: UndergroundRole,
    pub loot_table: Option<&'static str>,
}

struct Builder<'a> {
    anchor: &'a UndergroundSiteAnchor,
    min: BlockPos,
    max: BlockPos,
    size: [Coord; 3],
    blocks: BTreeMap<(Coord, Coord, Coord), UndergroundBlueprintBlock>,
}

impl<'a> Builder<'a> {
    fn new(anchor: &'a UndergroundSiteAnchor) -> Self {
        let (min, max) = underground_site_bbox(anchor);
        Self {
            anchor,
            min,
            max,
            size: anchor.size,
            blocks: BTreeMap::new(),
        }
    }

    fn put(&mut self, lx: Coord, ly: Coord, lz: Coord, id: &'static str, role: UndergroundRole) {
        self.put_raw([lx, ly, lz], id, role, None);
    }

    fn slot(&mut self, p: [Coord; 3], id: &'static str, role: UndergroundRole, idx: usize) {
        let lt = self.anchor.loot_tables;
        self.put_raw(p, id, role, lt.get(idx).or_else(|| lt.first()).copied());
    }

    fn put_raw(
        &mut self,
        p: [Coord; 3],
        block_id: &'static str,
        role: UndergroundRole,
        loot_table: Option<&'static str>,
    ) {
        let [sx, sy, sz] = self.size;
        if !(0..sx).contains(&p[0]) || !(0..sy).contains(&p[1]) || !(0..sz).contains(&p[2]) {
            return;
        }
        let (rx, rz) = rotate_local_xz(sx, sz, p[0], p[2], self.anchor.rotation);
        let (Some(x), Some(y), Some(z)) = (
            self.min.x.checked_add(rx),
            self.min.y.checked_add(p[1]),
            self.min.z.checked_add(rz),
        ) else {
            return;
        };
        if (self.min.x..=self.max.x).contains(&x)
            && (self.min.y..=self.max.y).contains(&y)
            && (self.min.z..=self.max.z).contains(&z)
        {
            self.blocks.insert(
                (y, z, x),
                UndergroundBlueprintBlock {
                    x,
                    y,
                    z,
                    block_id,
                    role,
                    loot_table,
                },
            );
        }
    }

    fn rect(&mut self, ly: Coord, pad: Coord, id: &'static str, r: UndergroundRole) {
        let xr = [pad, (self.size[0] - 1 - pad).max(pad)];
        let zr = [pad, (self.size[2] - 1 - pad).max(pad)];
        self.span(ly, xr, zr, id, r, true);
    }

    fn span(
        &mut self,
        ly: Coord,
        xr: [Coord; 2],
        zr: [Coord; 2],
        id: &'static str,
        r: UndergroundRole,
        hollow: bool,
    ) {
        for lz in zr[0]..=zr[1] {
            for lx in xr[0]..=xr[1] {
                if !hollow || lx == xr[0] || lx == xr[1] || lz == zr[0] || lz == zr[1] {
                    self.put(lx, ly, lz, id, r);
                }
            }
        }
    }

    fn pillar(&mut self, lx: Coord, lz: Coord, y0: Coord, y1: Coord, id: &'static str) {
        for ly in y0..=y1 {
            self.put(lx, ly, lz, id, UndergroundRole::Shell);
        }
    }
}

/// 生成单个地下遗迹锚点的完整确定性蓝图方块清单（按 `(y, z, x)` 升序）。
pub fn build_underground_blueprint(
    anchor: &UndergroundSiteAnchor,
) -> Vec<UndergroundBlueprintBlock> {
    let mut b = Builder::new(anchor);
    let [sx, sy, sz] = b.size;
    let (mx, mz, top) = (sx / 2, sz / 2, (sy - 1).max(1));
    use UndergroundRole as R;
    let (f, sh, sp, lc, v, sn, dt) = (
        R::Foundation,
        R::Shell,
        R::SpawnerAnchor,
        R::LootChest,
        R::Vault,
        R::SuspiciousNode,
        R::Detail,
    );
    match anchor.kind {
        UndergroundSiteKind::Mineshaft => {
            let (pk, lg) = ("base:oak_plank", "base:oak_log");
            b.span(0, [0, sx - 1], [mz - 1, mz + 1], pk, f, false);
            b.span(0, [mx - 1, mx + 1], [0, sz - 1], pk, f, false);
            for lx in 0..sx {
                b.put(lx, 1, mz, "base:rail", dt);
            }
            for lz in 0..sz {
                b.put(mx, 1, lz, "base:rail", dt);
            }
            for st in (2..sx).step_by(8) {
                b.pillar(st, mz - 1, 1, 4, lg);
                b.pillar(st, mz + 1, 1, 4, lg);
                b.put(st, 4, mz, pk, sh);
            }
            for st in (2..sz).step_by(8) {
                b.pillar(mx - 1, st, 1, 4, lg);
                b.pillar(mx + 1, st, 1, 4, lg);
                b.put(mx, 4, st, pk, sh);
            }
            let (ax, az) = ((mx + 6).min(sx - 3), (mz + 6).min(sz - 3));
            let (xr, zr) = ([ax - 2, ax + 2], [az - 2, az + 2]);
            b.span(0, xr, zr, pk, f, false);
            b.span(4, xr, zr, "base:oak_fence", sh, true);
            b.put(ax, 1, az, "base:mob_spawner", sp);
            for (lx, lz) in [(ax - 1, az), (ax + 1, az), (2, mz), (mx, sz - 3)] {
                b.put(lx, 2, lz, "base:cobweb", dt);
            }
            b.slot([(mx - 8).max(0), 1, mz], "base:minecart_chest", lc, 0);
            b.slot([mx, 1, (mz - 8).max(0)], "base:minecart_chest", lc, 0);
        }
        UndergroundSiteKind::Dungeon => {
            b.span(0, [0, sx - 1], [0, sz - 1], "base:mossy_cobble", f, false);
            for ly in 1..=top {
                b.rect(ly, 0, "base:cobble_stone", sh);
            }
            b.put(mx, 1, mz, "base:mob_spawner", sp);
            b.slot([1.min(sx - 1), 1, 1.min(sz - 1)], "base:loot_chest", lc, 0);
            b.slot(
                [(sx - 2).max(0), 1, (sz - 2).max(0)],
                "base:loot_chest",
                lc,
                0,
            );
        }
        UndergroundSiteKind::TrialChamber => {
            let (mid, hi) = ((top / 3).max(1), ((top * 2) / 3).max((top / 3).max(1) + 1));
            let (tb, cu) = ("base:tuff_brick", "base:oxidized_copper");
            b.rect(0, 0, tb, f);
            b.span(0, [mx - 8, mx + 8], [mz - 8, mz + 8], tb, f, false);
            b.span(0, [1, sx - 2], [mz - 2, mz + 2], tb, f, false);
            b.span(0, [mx - 2, mx + 2], [1, sz - 2], tb, f, false);
            b.rect(mid, 1, cu, sh);
            b.rect(hi, 1, cu, sh);
            b.rect(top, 0, tb, sh);
            for (lx, lz) in [(2, 2), (sx - 3, 2), (2, sz - 3), (sx - 3, sz - 3)] {
                b.pillar(lx, lz, 0, top, cu);
                b.put(lx, mid + 1, lz, "base:copper_bulb", dt);
            }
            for (lx, ly, lz) in [
                (mx - 12, 1, mz),
                (mx + 12, 1, mz),
                (mx, mid + 1, (mz - 12).max(1)),
                (mx, mid + 1, (mz + 12).min(sz - 2)),
            ] {
                b.put(lx, ly - 1, lz, tb, f);
                b.put(lx, ly, lz, "base:trial_spawner", sp);
            }
            b.slot([(mx - 6).max(0), 1, mz], "base:trial_vault", v, 0);
            b.put((mx + 6).min(sx - 1), mid, mz, cu, f);
            b.slot(
                [(mx + 6).min(sx - 1), mid + 1, mz],
                "base:ominous_vault",
                v,
                1,
            );
            b.slot([mx, 1, (mz - 6).max(0)], "base:loot_chest", lc, 0);
        }
        UndergroundSiteKind::AncientRoadRuins => {
            let (cap, tb, mb) = (top.clamp(2, 8), "base:terracotta_brick", "base:mud_brick");
            b.span(0, [mx - 2, mx + 2], [0, sz - 1], tb, f, false);
            b.span(0, [2, sx - 3], [mz - 4, mz + 4], tb, f, false);
            b.rect(1, 2, mb, sh);
            for (lx, lz) in [
                (mx - 3, mz - 3),
                (mx + 3, mz - 3),
                (mx - 3, mz + 3),
                (mx + 3, mz + 3),
            ] {
                b.pillar(lx, lz, 1, cap, mb);
            }
            b.span(cap, [mx - 3, mx + 3], [mz - 3, mz - 3], mb, sh, false);
            let (sg, ss) = ("base:suspicious_gravel", "base:suspicious_sand");
            for (lx, lz, id) in [
                (mx - 1, 2, sg),
                (mx + 1, 4, sg),
                (mx - 2, mz - 1, ss),
                (mx + 2, mz + 1, ss),
                (mx - 1, sz - 3, sg),
                (mx + 1, sz - 5, ss),
            ] {
                b.put(lx, 1, lz, id, sn);
            }
            b.put(
                (mx - 3).max(0),
                2,
                (mz + 2).min(sz - 1),
                "base:decorated_pot",
                dt,
            );
            b.slot([mx, 1, mz], "base:loot_chest", lc, 0);
        }
    }
    b.blocks.into_values().collect()
}

fn chunk_span(c: Coord) -> Option<(Coord, Coord)> {
    let lo = c.checked_mul(BLUEPRINT_CHUNK_SIZE)?;
    Some((lo, lo.checked_add(BLUEPRINT_CHUNK_SIZE - 1)?))
}

/// 返回落在指定 16×16 水平区块 `(chunk_x, chunk_z)` 内的地下蓝图方块（按 `(y, z, x)` 升序）。
pub fn blocks_in_chunk_xz(
    anchor: &UndergroundSiteAnchor,
    chunk_x: Coord,
    chunk_z: Coord,
) -> Vec<UndergroundBlueprintBlock> {
    let (Some((x0, x1)), Some((z0, z1))) = (chunk_span(chunk_x), chunk_span(chunk_z)) else {
        return vec![];
    };
    let (bmin, bmax) = underground_site_bbox(anchor);
    if bmax.x < x0 || bmin.x > x1 || bmax.z < z0 || bmin.z > z1 {
        return vec![];
    }
    build_underground_blueprint(anchor)
        .into_iter()
        .filter(|blk| (x0..=x1).contains(&blk.x) && (z0..=z1).contains(&blk.z))
        .collect()
}
