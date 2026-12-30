//! 终境浮空外岛三类结构（折跃果林、终境城高塔、浮空帆舰）的确定性体素蓝图块表与跨区块裁剪查询。
//!
//! 复用 [`VoidSiteKind`]、[`VoidSiteAnchor`] 与 [`void_site_bbox`]，
//! 并直接复用 [`BlueprintBlock`]、[`BlueprintRole`]、[`BLUEPRINT_CHUNK_SIZE`] 与 [`rotate_local_xz`]。
//! 所有方块坐标使用 64 位 [`Coord`] 安全映射，按 `(y, z, x)` 升序输出，
//! 且按 16×16 区块切分的并集与整块生成完全一致（无重无漏）。

pub use crate::surface_blueprint::{
    rotate_local_xz, BlueprintBlock, BlueprintRole, BLUEPRINT_CHUNK_SIZE,
};
use crate::void_loot::{SKY_SHIP_CHEST_LOOT, VOID_CITY_TOWER_LOOT, WARP_GROVE_CACHE_LOOT};
use crate::void_sites::{void_site_bbox, VoidSiteAnchor, VoidSiteKind};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

/// 返回指定终境结构类型对应的标志性核心标识方块 ID。
pub const fn void_site_marker_block(kind: VoidSiteKind) -> &'static str {
    match kind {
        VoidSiteKind::WarpGrove => "base:warp_grove_core",
        VoidSiteKind::VoidCity => "base:void_city_beacon",
        VoidSiteKind::SkyShip => "base:aero_glider_frame",
    }
}

struct Builder<'a> {
    anchor: &'a VoidSiteAnchor,
    min: BlockPos,
    max: BlockPos,
    size: [Coord; 3],
    blocks: BTreeMap<(Coord, Coord, Coord), BlueprintBlock>,
}

impl<'a> Builder<'a> {
    fn new(anchor: &'a VoidSiteAnchor) -> Self {
        let (min, max) = void_site_bbox(anchor);
        Self {
            anchor,
            min,
            max,
            size: anchor.size,
            blocks: BTreeMap::new(),
        }
    }

    fn put(&mut self, lx: Coord, ly: Coord, lz: Coord, id: &'static str, role: BlueprintRole) {
        self.put_raw([lx, ly, lz], id, role, None);
    }

    fn chest(&mut self, p: [Coord; 3], lt: &'static str) {
        self.put_raw(p, "base:loot_chest", BlueprintRole::LootChest, Some(lt));
    }

    fn put_raw(
        &mut self,
        p: [Coord; 3],
        block_id: &'static str,
        role: BlueprintRole,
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
                BlueprintBlock {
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

    fn span(
        &mut self,
        ly: Coord,
        xr: [Coord; 2],
        zr: [Coord; 2],
        id: &'static str,
        role: BlueprintRole,
        hollow: bool,
    ) {
        let [sx, _, sz] = self.size;
        if sx <= 0 || sz <= 0 {
            return;
        }
        let (x0, x1) = (xr[0].max(0), xr[1].min(sx - 1));
        let (z0, z1) = (zr[0].max(0), zr[1].min(sz - 1));
        if x0 > x1 || z0 > z1 {
            return;
        }
        for lz in z0..=z1 {
            for lx in x0..=x1 {
                if !hollow || lx == x0 || lx == x1 || lz == z0 || lz == z1 {
                    self.put(lx, ly, lz, id, role);
                }
            }
        }
    }

    fn pillar(&mut self, lx: Coord, lz: Coord, y0: Coord, y1: Coord, id: &'static str) {
        let sy = self.size[1];
        if sy <= 0 {
            return;
        }
        for ly in y0.max(0)..=y1.min(sy - 1) {
            self.put(lx, ly, lz, id, BlueprintRole::Shell);
        }
    }
}

fn build_warp_grove(b: &mut Builder<'_>) {
    use BlueprintRole as R;
    let (f, sh, mk) = (R::Foundation, R::Shell, R::Marker);
    let [sx, sy, sz] = b.size;
    let (mx, mz, top) = (sx / 2, sz / 2, (sy - 1).max(1));
    let mid = (top / 2).max(2);
    let (stone, stem, crn) = ("base:void_stone", "base:warp_stem", "base:warp_crown");
    b.span(0, [mx - 5, mx + 5], [mz - 5, mz + 5], stone, f, false);
    b.span(0, [mx - 9, mx + 9], [mz - 9, mz + 9], stone, f, true);
    b.pillar(mx, mz, 2, top - 3, stem);
    b.span(top - 3, [mx - 4, mx + 4], [mz - 4, mz + 4], crn, sh, true);
    b.span(top - 1, [mx - 2, mx + 2], [mz - 2, mz + 2], crn, sh, false);
    let off = (mx / 2).clamp(3, 7);
    for (dx, dz) in [(-off, -off), (off, -off), (-off, off), (off, off)] {
        let (lx, lz) = (mx + dx, mz + dz);
        b.put(lx, 0, lz, stone, f);
        b.pillar(lx, lz, 1, mid, stem);
        b.span(mid + 1, [lx - 1, lx + 1], [lz - 1, lz + 1], crn, sh, true);
        b.put(lx, (mid + 2).min(top), lz, "base:warp_fruit_node", mk);
    }
    let core = void_site_marker_block(VoidSiteKind::WarpGrove);
    b.put(mx, 1, mz, core, mk);
    b.put(mx, top, mz, "base:void_lamp", mk);
    b.put(mx, (top - 2).max(1), mz + 1, "base:warp_fruit_node", mk);
    let loot_id = WARP_GROVE_CACHE_LOOT.id;
    b.chest([(mx - 3).max(0), 1, mz], loot_id);
    b.chest([(mx + 3).min(sx - 1), 1, mz], loot_id);
}

fn build_void_city(b: &mut Builder<'_>) {
    use BlueprintRole as R;
    let (f, sh, mk) = (R::Foundation, R::Shell, R::Marker);
    let [sx, sy, sz] = b.size;
    let (mx, mz, top) = (sx / 2, sz / 2, (sy - 1).max(4));
    let floors = Coord::from(b.anchor.tower_floors.clamp(1, 4));
    let step = ((top - 8) / floors).max(4);
    let cy = (floors * step).min(top - 1).max(4);
    let (bk, pil, gl) = ("base:void_brick", "base:void_pillar", "base:void_glass");
    b.span(0, [mx - 14, mx + 14], [mz - 14, mz + 14], bk, f, false);
    b.span(0, [4, sx - 5], [mz - 3, mz + 3], bk, f, false);
    b.span(0, [mx - 3, mx + 3], [4, sz - 5], bk, f, false);
    let h = 9;
    for fl in 0..floors {
        let fy = (fl * step).min(cy - 1);
        let ly = (fy + 1).min(cy - 1);
        b.span(fy, [mx - h, mx + h], [mz - h, mz + h], bk, sh, true);
        b.put(mx - h, (fy + 2).min(cy - 1), mz, gl, sh);
        b.put(mx + h, (fy + 2).min(cy - 1), mz, gl, sh);
        b.put(mx, ly, mz - h + 1, "base:void_lamp", mk);
        b.put(mx - h + 1, ly, mz + h - 1, "base:void_turret_anchor", mk);
    }
    for (dx, dz) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
        b.pillar(mx + dx, mz + dz, 1, cy, pil);
    }
    let (cx0, cx1, cz0, cz1) = (mx - h - 1, mx + h + 1, mz - h - 1, mz + h + 1);
    b.span(cy, [cx0, cx1], [cz0, cz1], pil, sh, true);
    b.span(cy, [mx - 4, mx + 4], [mz - 4, mz + 4], bk, f, false);
    let by = (cy + 1).min(top);
    let beacon = void_site_marker_block(VoidSiteKind::VoidCity);
    b.put(mx, by, mz, beacon, mk);
    if b.anchor.has_sky_ship {
        let dx = (sx - 8).min(mx + 26);
        b.span(0, [dx - 3, dx + 3], [mz - 3, mz + 3], bk, f, false);
        b.pillar(dx, mz, 1, (cy / 2).max(3), pil);
        b.put(dx, (cy / 2 + 1).min(top), mz, "base:void_dock_beacon", mk);
    }
    let tl = VOID_CITY_TOWER_LOOT.id;
    b.chest([(mx - 5).max(0), 1, (mz - 5).max(0)], tl);
    b.chest([(mx + 5).min(sx - 1), 1, (mz + 5).min(sz - 1)], tl);
    b.chest([mx, by, (mz + 3).min(sz - 1)], SKY_SHIP_CHEST_LOOT.id);
}

fn build_sky_ship(b: &mut Builder<'_>) {
    use BlueprintRole as R;
    let (f, sh, mk) = (R::Foundation, R::Shell, R::Marker);
    let [sx, sy, sz] = b.size;
    let (mx, mz, top) = (sx / 2, sz / 2, (sy - 1).max(6));
    let (bk, pil, sail) = ("base:void_brick", "base:void_pillar", "base:void_sail");
    b.span(0, [4, sx - 5], [mz - 3, mz + 3], bk, f, false);
    b.span(1, [1, sx - 2], [mz - 1, mz + 1], bk, f, false);
    b.span(1, [4, sx - 5], [mz - 4, mz + 4], bk, sh, true);
    b.span(4, [4, sx - 5], [mz - 4, mz + 4], bk, sh, true);
    let (cx0, cx1, cy) = ((sx - 14).max(mx + 2), sx - 5, 5.min(top - 2));
    b.span(cy, [cx0, cx1], [mz - 3, mz + 3], bk, sh, true);
    b.span(
        (cy + 3).min(top - 1),
        [cx0, cx1],
        [mz - 3, mz + 3],
        pil,
        sh,
        true,
    );
    for mast_x in [(mx - 6).max(3), (mx + 5).min(sx - 4)] {
        b.pillar(mast_x, mz, 2, top - 1, pil);
        b.span(
            (top - 3).max(4),
            [mast_x, mast_x],
            [mz - 5, mz + 5],
            sail,
            sh,
            false,
        );
        b.put(mast_x, top, mz, "base:void_lamp", mk);
    }
    let glider = void_site_marker_block(VoidSiteKind::SkyShip);
    b.put(mx, 2, mz, glider, mk);
    b.put((cx0 + 2).min(sx - 2), cy + 1, mz, "base:sky_ship_helm", mk);
    b.put(2.min(sx - 1), 2, mz, "base:warden_trophy_mount", mk);
    b.put(
        (mx - 8).max(2),
        5.min(top),
        mz,
        "base:void_turret_anchor",
        mk,
    );
    let loot_id = SKY_SHIP_CHEST_LOOT.id;
    b.chest([(mx - 2).max(0), 1, (mz - 2).max(0)], loot_id);
    b.chest([(cx0 + 1).min(sx - 2), 1, (mz + 2).min(sz - 1)], loot_id);
}

/// 生成单个终境浮空外岛结构锚点的完整确定性蓝图方块清单（按 `(y, z, x)` 升序）。
pub fn build_void_blueprint(anchor: &VoidSiteAnchor) -> Vec<BlueprintBlock> {
    let mut b = Builder::new(anchor);
    match anchor.kind {
        VoidSiteKind::WarpGrove => build_warp_grove(&mut b),
        VoidSiteKind::VoidCity => build_void_city(&mut b),
        VoidSiteKind::SkyShip => build_sky_ship(&mut b),
    }
    b.blocks.into_values().collect()
}

fn chunk_span(c: Coord) -> Option<(Coord, Coord)> {
    let lo = c.checked_mul(BLUEPRINT_CHUNK_SIZE)?;
    Some((lo, lo.checked_add(BLUEPRINT_CHUNK_SIZE - 1)?))
}

/// 返回落在指定 16×16 水平区块 `(chunk_x, chunk_z)` 内的终境蓝图方块（按 `(y, z, x)` 升序）。
pub fn blocks_in_chunk_xz(
    anchor: &VoidSiteAnchor,
    chunk_x: Coord,
    chunk_z: Coord,
) -> Vec<BlueprintBlock> {
    let (Some((x0, x1)), Some((z0, z1))) = (chunk_span(chunk_x), chunk_span(chunk_z)) else {
        return vec![];
    };
    let (bmin, bmax) = void_site_bbox(anchor);
    if bmax.x < x0 || bmin.x > x1 || bmax.z < z0 || bmin.z > z1 {
        return vec![];
    }
    build_void_blueprint(anchor)
        .into_iter()
        .filter(|blk| (x0..=x1).contains(&blk.x) && (z0..=z1).contains(&blk.z))
        .collect()
}
