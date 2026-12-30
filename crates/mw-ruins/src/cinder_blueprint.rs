//! 炽隙要塞与堡垒遗迹（4 类构型）的确定性体素蓝图块表与跨区块裁剪查询。
//!
//! 复用 [`CinderSiteKind`]、[`BastionLayout`]、[`CinderSiteAnchor`] 与 [`cinder_site_bbox`]，
//! 并直接复用 [`BlueprintBlock`]、[`BlueprintRole`]、[`BLUEPRINT_CHUNK_SIZE`] 与 [`rotate_local_xz`]。
//! 所有方块坐标使用 64 位 [`Coord`] 安全映射，按 `(y, z, x)` 升序输出，
//! 且按 16×16 区块切分的并集与整块生成完全一致（无重无漏）。

use crate::cinder_loot::{bastion_loot_table, citadel_loot_table, GOLD_BLOCK_ITEM};
use crate::cinder_sites::{cinder_site_bbox, BastionLayout, CinderSiteAnchor, CinderSiteKind};
pub use crate::surface_blueprint::{
    rotate_local_xz, BlueprintBlock, BlueprintRole, BLUEPRINT_CHUNK_SIZE,
};
use mw_world::{BlockPos, Coord};
use std::collections::BTreeMap;

/// 返回指定堡垒构型对应的标志性标识方块 ID。
pub const fn bastion_marker_block(layout: BastionLayout) -> &'static str {
    match layout {
        BastionLayout::Bridge => "base:bastion_bridge_marker",
        BastionLayout::Stables => "base:bastion_stables_marker",
        BastionLayout::Housing => "base:bastion_housing_marker",
        BastionLayout::Treasury => "base:bastion_treasury_marker",
    }
}

struct Builder<'a> {
    anchor: &'a CinderSiteAnchor,
    min: BlockPos,
    max: BlockPos,
    size: [Coord; 3],
    blocks: BTreeMap<(Coord, Coord, Coord), BlueprintBlock>,
}

impl<'a> Builder<'a> {
    fn new(anchor: &'a CinderSiteAnchor) -> Self {
        let (min, max) = cinder_site_bbox(anchor);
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

    fn rect(&mut self, ly: Coord, pad: Coord, id: &'static str, role: BlueprintRole) {
        let xr = [pad, (self.size[0] - 1 - pad).max(pad)];
        let zr = [pad, (self.size[2] - 1 - pad).max(pad)];
        self.span(ly, xr, zr, id, role, true);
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
        let (x0, x1) = (xr[0].max(0), xr[1].min(self.size[0] - 1));
        let (z0, z1) = (zr[0].max(0), zr[1].min(self.size[2] - 1));
        for lz in z0..=z1 {
            for lx in x0..=x1 {
                if !hollow || lx == x0 || lx == x1 || lz == z0 || lz == z1 {
                    self.put(lx, ly, lz, id, role);
                }
            }
        }
    }

    fn pillar(&mut self, lx: Coord, lz: Coord, y0: Coord, y1: Coord, id: &'static str) {
        for ly in y0.max(0)..=y1.min(self.size[1] - 1) {
            self.put(lx, ly, lz, id, BlueprintRole::Shell);
        }
    }
}

fn build_citadel(b: &mut Builder<'_>) {
    use BlueprintRole as R;
    let (f, sh, mk) = (R::Foundation, R::Shell, R::Marker);
    let [sx, sy, sz] = b.size;
    let (mx, mz, top) = (sx / 2, sz / 2, (sy - 1).max(1));
    let (deck, brick, fence) = ((top / 2).max(1), "base:cinder_brick", "base:cinder_fence");
    b.span(0, [0, sx - 1], [mz - 3, mz + 3], brick, f, false);
    b.span(0, [mx - 3, mx + 3], [0, sz - 1], brick, f, false);
    b.span(0, [mx - 6, mx + 6], [mz - 6, mz + 6], brick, f, false);
    b.span(deck, [0, sx - 1], [mz - 2, mz + 2], brick, sh, true);
    b.span(deck, [mx - 2, mx + 2], [0, sz - 1], brick, sh, true);
    b.rect(1, 0, fence, sh);
    b.rect(top, (mx / 3).max(2), brick, sh);
    let (step_x, step_z) = ((sx / 4).max(4), (sz / 4).max(4));
    for sx_off in [-step_x, step_x] {
        for sz_off in [-3, 3] {
            b.pillar(mx + sx_off, mz + sz_off, 0, top, brick);
        }
    }
    for sz_off in [-step_z, step_z] {
        for sx_off in [-3, 3] {
            b.pillar(mx + sx_off, mz + sz_off, 0, top, brick);
        }
    }
    b.put(mx, 1, mz, "base:cinder_citadel_marker", mk);
    for (lx, lz) in [(mx - 4, mz - 4), (mx - 4, mz + 4)] {
        b.put(lx, 0, lz, "base:soul_sand", f);
        b.put(lx, 1, lz, "base:cinder_wart", mk);
    }
    for (lx, lz) in [(mx + step_x, mz), (mx - step_x, mz)] {
        b.put(lx, deck, lz, brick, f);
        b.put(lx, (deck + 1).min(top), lz, "base:ember_spawner", mk);
    }
    let (brew_id, gold_id) = (citadel_loot_table(false).id, citadel_loot_table(true).id);
    b.chest([(mx - 2).max(0), 1, (mz - 4).max(0)], brew_id);
    b.chest([(mx + 2).min(sx - 1), 1, (mz + 4).min(sz - 1)], gold_id);
    b.chest([mx, 1, (mz + step_z).min(sz - 1)], gold_id);
}

fn build_bastion(b: &mut Builder<'_>, layout: BastionLayout) {
    use BlueprintRole as R;
    let (f, sh, mk) = (R::Foundation, R::Shell, R::Marker);
    let [sx, sy, sz] = b.size;
    let (mx, mz, top, mid) = (
        sx / 2,
        sz / 2,
        (sy - 1).max(1),
        ((sy - 1).max(1) / 2).max(1),
    );
    let (pol, brick, gilded) = (
        "base:blackstone_polished",
        "base:blackstone_brick",
        "base:blackstone_gilded",
    );
    let loot_id = bastion_loot_table(layout).id;

    // 公共堡垒外墙地基、四角城垛与镶金饰边
    b.rect(0, 0, pol, f);
    b.rect(1, 0, brick, sh);
    b.rect(mid, 0, brick, sh);
    b.rect(top, 0, gilded, sh);
    for (lx, lz) in [(1, 1), (sx - 2, 1), (1, sz - 2), (sx - 2, sz - 2)] {
        b.pillar(lx, lz, 0, top, brick);
    }
    b.put(mx, 1, mz, bastion_marker_block(layout), mk);

    match layout {
        BastionLayout::Bridge => {
            b.span(0, [2, sx - 3], [mz - 4, mz + 4], pol, f, false);
            b.span(mid, [2, sx - 3], [mz - 3, mz + 3], brick, sh, true);
            b.span(
                top.min(mid + 4),
                [mx - 6, mx + 6],
                [mz - 3, mz + 3],
                gilded,
                sh,
                true,
            );
            b.put(mx, (mid + 1).min(top), mz, "base:bastion_brute_anchor", mk);
            b.put((mx - 8).max(1), 1, mz, "base:lantern_cinder", mk);
            b.chest([(mx - 6).max(1), 1, (mz - 2).max(1)], loot_id);
            b.chest([(mx + 6).min(sx - 2), 1, (mz + 2).min(sz - 2)], loot_id);
        }
        BastionLayout::Stables => {
            b.span(0, [4, sx - 5], [4, sz - 5], pol, f, false);
            for (lx, lz) in [
                (mx - 6, mz - 6),
                (mx + 6, mz - 6),
                (mx - 6, mz + 6),
                (mx + 6, mz + 6),
            ] {
                b.pillar(lx, lz, 1, mid, brick);
            }
            b.span(mid, [4, sx - 5], [4, sz - 5], brick, sh, true);
            let pen = "base:beast_pen_anchor";
            b.put((mx - 4).max(1), 1, (mz - 4).max(1), pen, mk);
            b.put((mx + 4).min(sx - 2), 1, (mz + 4).min(sz - 2), pen, mk);
            b.put(mx, 0, (mz - 5).max(0), "base:soul_sand", f);
            b.chest([(mx - 5).max(1), 1, mz], loot_id);
            b.chest([(mx + 5).min(sx - 2), 1, mz], loot_id);
        }
        BastionLayout::Housing => {
            let lo = (top / 3).max(1);
            let hi = ((top * 2) / 3).max(lo + 1).min(top);
            b.span(0, [mx - 8, mx + 8], [mz - 8, mz + 8], pol, f, false);
            b.rect(lo, 2, brick, sh);
            b.rect(hi, 2, brick, sh);
            b.put(mx - 3, 0, mz, "base:soul_sand", f);
            b.put(mx - 3, 1, mz, "base:cinder_wart", mk);
            b.put(mx + 3, 1, mz, "base:bastion_brute_anchor", mk);
            b.chest([(mx - 6).max(1), 1, (mz - 6).max(1)], loot_id);
            b.chest([(mx + 6).min(sx - 2), 1, (mz + 6).min(sz - 2)], loot_id);
            b.chest([mx, 1, (mz + 6).min(sz - 2)], loot_id);
        }
        BastionLayout::Treasury => {
            b.span(0, [mx - 7, mx + 7], [mz - 7, mz + 7], pol, f, false);
            let moat = "base:lava_source";
            b.span(0, [mx - 9, mx + 9], [mz - 9, mz + 9], moat, mk, true);
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                b.put(mx + dx, 1, mz + dz, GOLD_BLOCK_ITEM, mk);
            }
            b.put(mx, 1, (mz - 4).max(1), "base:magma_cube_spawner", mk);
            b.put(mx - 4, top, mz, "base:chain_iron", sh);
            b.put(mx + 4, top, mz, "base:chain_iron", sh);
            b.chest([(mx - 3).max(1), 1, (mz - 3).max(1)], loot_id);
            b.chest([(mx + 3).min(sx - 2), 1, (mz - 3).max(1)], loot_id);
            b.chest([mx, 1, (mz + 3).min(sz - 2)], loot_id);
        }
    }
}

/// 生成单个炽隙遗迹锚点的完整确定性蓝图方块清单（按 `(y, z, x)` 升序）。
pub fn build_cinder_blueprint(anchor: &CinderSiteAnchor) -> Vec<BlueprintBlock> {
    let mut b = Builder::new(anchor);
    match anchor.kind {
        CinderSiteKind::Citadel => build_citadel(&mut b),
        CinderSiteKind::Bastion => {
            let layout = anchor.bastion_layout.unwrap_or(BastionLayout::Bridge);
            build_bastion(&mut b, layout);
        }
    }
    b.blocks.into_values().collect()
}

fn chunk_span(c: Coord) -> Option<(Coord, Coord)> {
    let lo = c.checked_mul(BLUEPRINT_CHUNK_SIZE)?;
    Some((lo, lo.checked_add(BLUEPRINT_CHUNK_SIZE - 1)?))
}

/// 返回落在指定 16×16 水平区块 `(chunk_x, chunk_z)` 内的炽隙蓝图方块（按 `(y, z, x)` 升序）。
pub fn blocks_in_chunk_xz(
    anchor: &CinderSiteAnchor,
    chunk_x: Coord,
    chunk_z: Coord,
) -> Vec<BlueprintBlock> {
    let (Some((x0, x1)), Some((z0, z1))) = (chunk_span(chunk_x), chunk_span(chunk_z)) else {
        return vec![];
    };
    let (bmin, bmax) = cinder_site_bbox(anchor);
    if bmax.x < x0 || bmin.x > x1 || bmax.z < z0 || bmin.z > z1 {
        return vec![];
    }
    build_cinder_blueprint(anchor)
        .into_iter()
        .filter(|blk| (x0..=x1).contains(&blk.x) && (z0..=z1).contains(&blk.z))
        .collect()
}
