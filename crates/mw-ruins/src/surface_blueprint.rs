//! 地表与海洋探索结构的确定性体素蓝图块表与跨区块裁剪查询。
//!
//! 复用 [`SurfaceStructureKind`]、[`CampTheme`]、[`CampPalette`] 与 [`surface_site_bbox`]，
//! 按 64 位 [`Coord`] 与 4 向顺时针旋转输出相对落点方块清单，保证所有方块严格落在包围盒内，
//! 且按 16×16 区块切分的并集与整块生成完全一致。

use crate::surface_sites::SurfaceStructureKind;
use crate::surface_sites_query::{surface_site_bbox, SurfaceSiteAnchor};
use crate::surface_sites_themes::{CampPalette, CampTheme};
use mw_world::Coord;
use std::collections::BTreeMap;

/// 水平区块边长（世界格）。
pub const BLUEPRINT_CHUNK_SIZE: Coord = 16;

/// 蓝图方块在结构中的语义角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlueprintRole {
    /// 地基、基座或地下室地板。
    Foundation,
    /// 外壳、墙体、屋顶或柱架。
    Shell,
    /// 绑定战利品表 ID 的宝箱槽位。
    LootChest,
    /// 关键机关、标识点或功能核心。
    Marker,
}

/// 一个已完成旋转与世界坐标映射的确定性蓝图方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlueprintBlock {
    pub x: Coord,
    pub y: Coord,
    pub z: Coord,
    pub block_id: &'static str,
    pub role: BlueprintRole,
    pub loot_table: Option<&'static str>,
}

/// 将未旋转尺寸 `(sx, sz)` 内的局部 `(lx, lz)` 顺时针旋转 `rotation % 4` 次。
pub const fn rotate_local_xz(
    sx: Coord,
    sz: Coord,
    lx: Coord,
    lz: Coord,
    rot: u8,
) -> (Coord, Coord) {
    match rot % 4 {
        0 => (lx, lz),
        1 => (sz - 1 - lz, lx),
        2 => (sx - 1 - lx, sz - 1 - lz),
        _ => (lz, sx - 1 - lx),
    }
}

struct Builder<'a> {
    anchor: &'a SurfaceSiteAnchor,
    min: [Coord; 3],
    max: [Coord; 3],
    sx: Coord,
    sy: Coord,
    sz: Coord,
    blocks: BTreeMap<(Coord, Coord, Coord), BlueprintBlock>,
}

impl<'a> Builder<'a> {
    fn new(anchor: &'a SurfaceSiteAnchor) -> Self {
        let (min, max) = surface_site_bbox(anchor);
        let [sx, sy, sz] = anchor.size;
        Self {
            anchor,
            min,
            max,
            sx,
            sy,
            sz,
            blocks: BTreeMap::new(),
        }
    }

    fn put(&mut self, lx: Coord, ly: Coord, lz: Coord, id: &'static str, role: BlueprintRole) {
        self.put_raw(lx, ly, lz, id, role, None);
    }

    fn loot(&mut self, lx: Coord, ly: Coord, lz: Coord, idx: usize) {
        let lt = self.anchor.loot_tables;
        let t = lt.get(idx).or_else(|| lt.first()).copied();
        self.put_raw(lx, ly, lz, "base:loot_chest", BlueprintRole::LootChest, t);
    }

    fn put_raw(
        &mut self,
        lx: Coord,
        ly: Coord,
        lz: Coord,
        block_id: &'static str,
        role: BlueprintRole,
        loot_table: Option<&'static str>,
    ) {
        if !(0..self.sx).contains(&lx) || !(0..self.sz).contains(&lz) {
            return;
        }
        let (rx, rz) = rotate_local_xz(self.sx, self.sz, lx, lz, self.anchor.rotation);
        let (Some(x), Some(y), Some(z)) = (
            self.min[0].checked_add(rx),
            self.anchor.y.checked_add(ly),
            self.min[2].checked_add(rz),
        ) else {
            return;
        };
        if !(self.min[0]..=self.max[0]).contains(&x)
            || !(self.min[1]..=self.max[1]).contains(&y)
            || !(self.min[2]..=self.max[2]).contains(&z)
        {
            return;
        }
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

    fn rect(&mut self, ly: Coord, pad: Coord, id: &'static str, role: BlueprintRole) {
        let (x0, x1) = (pad, (self.sx - 1 - pad).max(pad));
        let (z0, z1) = (pad, (self.sz - 1 - pad).max(pad));
        for lx in x0..=x1 {
            self.put(lx, ly, z0, id, role);
            self.put(lx, ly, z1, id, role);
        }
        for lz in z0..=z1 {
            self.put(x0, ly, lz, id, role);
            self.put(x1, ly, lz, id, role);
        }
    }

    fn shell(&mut self, y_top: Coord, wall: &'static str, base: &'static str) {
        let (x1, z1) = (self.sx - 1, self.sz - 1);
        self.rect(-1, 0, base, BlueprintRole::Foundation);
        self.rect(0, 0, wall, BlueprintRole::Shell);
        for ly in 0..=y_top {
            for (lx, lz) in [(0, 0), (x1, 0), (0, z1), (x1, z1)] {
                self.put(lx, ly, lz, wall, BlueprintRole::Shell);
            }
        }
        self.rect(y_top, 0, wall, BlueprintRole::Shell);
    }
}

/// 生成单个结构锚点的完整确定性蓝图方块清单（按 `(y, z, x)` 升序）。
pub fn build_surface_blueprint(anchor: &SurfaceSiteAnchor) -> Vec<BlueprintBlock> {
    let mut b = Builder::new(anchor);
    let (mx, mz, top, deep) = (
        b.sx / 2,
        b.sz / 2,
        (b.sy - 1).max(0),
        -anchor.depth_below_ground,
    );
    use BlueprintRole::{Foundation, Marker, Shell};
    use SurfaceStructureKind::*;
    match anchor.kind {
        DesertPyramid => {
            b.shell(top.min(6), "base:sandstone_cut", "base:sandstone_base");
            b.rect(top, (mx / 2).max(1), "base:sandstone_cap", Shell);
            let vy = deep.min(-2);
            b.rect(vy, mx.saturating_sub(2), "base:sandstone_base", Foundation);
            b.put(mx, vy + 1, mz, "base:pressure_plate", Marker);
            b.put(mx - 1, vy, mz, "base:arch_sand", Marker);
            b.loot(mx + 1, vy + 1, mz, 0);
            b.loot(mx - 1, vy + 1, mz, 1);
        }
        DesertWell => {
            b.shell(top, "base:sandstone_block", "base:sandstone_base");
            b.put(mx, 0, mz, "base:water_source", Marker);
            b.put(mx, deep.max(-2), mz, "base:arch_sand", Marker);
            b.loot(mx, -1, mz, 0);
        }
        JungleTemple => {
            b.shell(top, "base:mossy_stone", "base:cobble_base");
            b.put(mx, 1, 1.min(b.sz - 1), "base:lever_panel", Marker);
            b.put(mx, 1, mz, "base:tripwire_hook", Marker);
            b.put(mx + 1, 1, mz, "base:dart_dispenser", Marker);
            b.loot(mx - 1, 1, mz, 0);
            b.loot(mx + 1, 0, mz, 1);
        }
        SwampHut => {
            b.shell(top, "base:spruce_plank", "base:oak_log_piling");
            b.put(mx, 1, mz, "base:cauldron", Marker);
            b.put(mx - 1, 1, mz, "base:craft_table", Marker);
            b.loot(mx + 1, 1, mz, 0);
        }
        Igloo => {
            b.shell(top, "base:snow_block", "base:packed_ice");
            b.put(mx, 0, mz, "base:basement_hatch", Marker);
            b.put(mx, 1, mz, "base:carpet_white", Marker);
            let by = (deep + 1).min(-2);
            b.rect(by, (mx / 2).max(1), "base:stone_brick", Foundation);
            b.put(mx, by + 1, mz, "base:brewing_stand", Marker);
            b.loot(mx + 1, by + 1, mz, 0);
            b.loot(mx - 1, by + 1, mz, 1);
        }
        Shipwreck => {
            b.shell(top.min(4), "base:hull_timber", "base:keel_timber");
            for ly in 0..=top {
                b.put(mx, ly, mz, "base:mast_pole", Marker);
            }
            let dy = 1.min(top);
            b.put(mx, 2.min(top), b.sz - 2, "base:helm_wheel", Marker);
            b.loot(mx - 1, dy, 2.min(b.sz - 1), 0);
            b.loot(mx + 1, dy, mz, 1);
            b.loot(mx, dy, (b.sz - 3).max(0), 2);
        }
        OceanRuins => {
            b.shell(top, "base:prism_stone", "base:ocean_cobble");
            b.put(mx, 1.min(top), mz, "base:lantern_sea", Marker);
            b.put(mx - 1, -1, mz, "base:silt_sand", Marker);
            b.loot(mx + 1, 0, mz, 0);
            b.loot(mx - 1, 0, mz, 1);
        }
        OceanMonument => {
            b.shell(top, "base:prism_brick", "base:prism_foundation");
            b.rect(top / 2, (mx / 3).max(2), "base:prism_shell", Shell);
            b.put(mx, top / 2, mz, "base:gold_core", Marker);
            b.put(mx + 2, top / 2, mz, "base:sponge_block", Marker);
            b.put(mx, top, mz, "base:guardian_anchor", Marker);
            b.loot(mx - 2, top / 2, mz, 0);
            b.loot(mx + 2, top / 2 + 1, mz, 1);
        }
        WoodlandMansion => {
            b.shell(top, "base:dark_timber", "base:cobble_base");
            b.rect(top / 2, 1, "base:dark_floor", Shell);
            b.put(mx, 1, mz, "base:hearth_altar", Marker);
            b.put(mx + 2, top / 2 + 1, mz, "base:mechanism_core", Marker);
            b.put(mx, top - 1, mz, "base:totem_pedestal", Marker);
            b.loot(mx - 2, 1, mz, 0);
            b.loot(mx + 2, top - 1, mz, 1);
        }
        RaiderOutpost => {
            b.shell(top, "base:oak_tower_wall", "base:cobble_base");
            b.put(mx, 1, 2.min(b.sz - 1), "base:cage_bars", Marker);
            b.put(mx, top, mz, "base:banner_pole", Marker);
            b.put(mx, (top - 2).max(1), mz, "base:captain_anchor", Marker);
            b.loot(mx + 1, (top - 1).max(0), mz, 0);
        }
        RuinedPortal => {
            b.rect(-1, 0, "base:magma_stone", Foundation);
            for ly in 0..=top.min(6) {
                b.put(mx - 2, ly, mz, "base:rift_stone", Marker);
                b.put(mx + 2, ly, mz, "base:rift_stone", Marker);
            }
            b.put(mx, top.min(6), mz, "base:gold_block", Marker);
            b.put(mx - 1, 0, mz, "base:rift_stone", Shell);
            b.put(mx + 1, 0, mz, "base:rift_stone", Shell);
            b.loot(mx, 0, (mz + 2).min(b.sz - 1), 0);
        }
        AbandonedCamp => {
            let p: CampPalette = anchor.camp_theme.unwrap_or(CampTheme::Steppe).palette();
            b.rect(-1, 1, p.ground_patch, Foundation);
            b.put(mx, 0, mz, p.hearth, Marker);
            b.put(mx - 2, 0, mz, p.seat, Shell);
            b.put(mx + 2, 0, mz, p.bedding, Shell);
            b.loot(mx, 0, (mz - 2).max(0), 0);
            b.loot(mx, 0, (mz + 2).min(b.sz - 1), 1);
        }
    }
    b.blocks.into_values().collect()
}

fn chunk_span(c: Coord) -> Option<(Coord, Coord)> {
    let lo = c.checked_mul(BLUEPRINT_CHUNK_SIZE)?;
    Some((lo, lo.checked_add(BLUEPRINT_CHUNK_SIZE - 1)?))
}

/// 返回落在指定 16×16 水平区块 `(chunk_x, chunk_z)` 内的蓝图方块（按 `(y, z, x)` 升序）。
pub fn blocks_in_chunk_xz(
    anchor: &SurfaceSiteAnchor,
    chunk_x: Coord,
    chunk_z: Coord,
) -> Vec<BlueprintBlock> {
    let (Some((x0, x1)), Some((z0, z1))) = (chunk_span(chunk_x), chunk_span(chunk_z)) else {
        return vec![];
    };
    let (bmin, bmax) = surface_site_bbox(anchor);
    if bmax[0] < x0 || bmin[0] > x1 || bmax[2] < z0 || bmin[2] > z1 {
        return vec![];
    }
    build_surface_blueprint(anchor)
        .into_iter()
        .filter(|blk| (x0..=x1).contains(&blk.x) && (z0..=z1).contains(&blk.z))
        .collect()
}
