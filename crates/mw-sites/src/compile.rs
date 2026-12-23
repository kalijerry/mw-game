//! 站点蓝图编译器：将 [`Piece`] 序列编译为按 `16×16×16` 区块分桶的操作列表。
//!
//! 完整支持 `Cuboid`、`HollowBox`、`Arch`、`Ring`、`Stair`、`Fixture` 栅格化，
//! 并提供接入 Pass B（坡地地基）、Pass E（风化）与 Pass F（安全）的 [`compile_site_weathered`]。

use crate::grammar::{arch_cells, ring_points_xz, spiral_stair_cells, straight_stair_cells};
use crate::ir::{FixtureKind, Pass, Piece};
use crate::palette::{BlockPalette, MatToken};
use crate::plan::Tier;
pub use crate::safety::compile_site_weathered;
use crate::sieve::PlannedSite;
pub use crate::smoke::smoke_pieces;
use mw_world::BlockId;
use mw_worldgen::access::SIZE;
use mw_worldgen::biome::Biome;
use std::collections::{BTreeMap, BTreeSet};

/// 归入单个 `16×16×16` 区块桶的一条写入操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkOp {
    /// 所属绘制遍次。
    pub pass: Pass,
    /// 世界坐标 `[x, y, z]`。
    pub world: [i64; 3],
    /// 待写入方块编号。
    pub block: BlockId,
}

/// 已编译并按 `16×16×16` 区块分桶索引的站点蓝图。
#[derive(Clone, Debug)]
pub struct CompiledSite {
    /// 站点标识。
    pub id: u64,
    /// 所属层级。
    pub tier: Tier,
    /// 按区块坐标 `(cx, cy, cz)` 索引的操作桶（`BTreeMap` 保证顺序确定）。
    pub buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>>,
}

impl CompiledSite {
    /// 取出覆盖指定区块原点 `(ox, oy, oz)` 的操作列表（无命中返回空切片）。
    pub fn bucket(&self, ox: i64, oy: i64, oz: i64) -> &[ChunkOp] {
        let key = (
            ox.div_euclid(SIZE),
            oy.div_euclid(SIZE),
            oz.div_euclid(SIZE),
        );
        self.buckets.get(&key).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn resolve_fixture(palette: &BlockPalette, kind: FixtureKind) -> BlockId {
    match kind {
        FixtureKind::Lantern => palette.lantern,
        FixtureKind::Torch => palette.torch,
        FixtureKind::Campfire => palette.campfire,
        FixtureKind::Bell => palette.bell,
        FixtureKind::Workbench => palette.workbench,
        FixtureKind::Furnace => palette.furnace,
        FixtureKind::Chest => palette.chest,
        FixtureKind::SealedChest => palette.sealed_chest,
        FixtureKind::SealedArchive => palette.sealed_archive,
        FixtureKind::SignalLamp => palette
            .signals
            .and_then(|s| s.signal_lamp)
            .unwrap_or(palette.lantern),
    }
}

pub(crate) fn bucket_ops(
    site: &PlannedSite,
    iter: impl IntoIterator<Item = ChunkOp>,
) -> CompiledSite {
    let mut buckets: BTreeMap<(i64, i64, i64), Vec<ChunkOp>> = BTreeMap::new();
    for op in iter {
        if !(1..255).contains(&op.world[1]) {
            continue;
        }
        let key = (
            op.world[0].div_euclid(SIZE),
            op.world[1].div_euclid(SIZE),
            op.world[2].div_euclid(SIZE),
        );
        buckets.entry(key).or_default().push(op);
    }
    for ops in buckets.values_mut() {
        ops.sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    }
    CompiledSite {
        id: site.id,
        tier: site.tier,
        buckets,
    }
}

pub(crate) fn rasterize_pieces(
    site: &PlannedSite,
    pieces: &[Piece],
    palette: &BlockPalette,
    protected: &mut BTreeSet<[i64; 3]>,
    required_path: &mut BTreeSet<[i64; 3]>,
    hearths: &mut Vec<[i64; 3]>,
) -> BTreeMap<[i64; 3], (Pass, BlockId)> {
    let biome: Biome = site.metrics.dominant_biome;
    let mut grid: BTreeMap<[i64; 3], (Pass, BlockId)> = BTreeMap::new();
    let mut put = |pass: Pass, lx: i16, ly: i16, lz: i16, block: BlockId| -> [i64; 3] {
        let w = [
            site.anchor[0] + i64::from(lx),
            site.anchor[1] + i64::from(ly),
            site.anchor[2] + i64::from(lz),
        ];
        if (1..255).contains(&w[1]) {
            match grid.get(&w) {
                Some(&(old_pass, _)) if old_pass > pass => {}
                _ => {
                    grid.insert(w, (pass, block));
                }
            }
        }
        w
    };

    for piece in pieces {
        match *piece {
            Piece::Cuboid {
                min, max, token, ..
            } => {
                let block = palette.resolve(biome, token);
                let pass = match token {
                    MatToken::Air => Pass::Excavate,
                    MatToken::Floor | MatToken::DockPlank => Pass::Foundation,
                    _ => Pass::Shell,
                };
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        for x in min[0]..=max[0] {
                            put(pass, x, y, z, block);
                        }
                    }
                }
            }
            Piece::HollowBox {
                min,
                max,
                wall,
                air,
            } => {
                let block = palette.resolve(biome, wall);
                for y in min[1]..=max[1] {
                    for z in min[2]..=max[2] {
                        for x in min[0]..=max[0] {
                            let edge = x == min[0]
                                || x == max[0]
                                || y == min[1]
                                || y == max[1]
                                || z == min[2]
                                || z == max[2];
                            if edge {
                                put(Pass::Shell, x, y, z, block);
                            } else if air {
                                put(Pass::Excavate, x, y, z, palette.air);
                            }
                        }
                    }
                }
            }
            Piece::Arch {
                origin,
                span,
                rise,
                depth,
                axis,
                token,
            } => {
                let block = palette.resolve(biome, token);
                for [x, y, z] in arch_cells(origin, span, rise, depth, axis) {
                    put(Pass::Shell, x, y, z, block);
                }
            }
            Piece::Ring {
                base,
                radius,
                height,
                thickness,
                token,
            } => {
                let block = palette.resolve(biome, token);
                let pts = ring_points_xz(radius, thickness);
                for dy in 0..i16::from(height.max(1)) {
                    let y = base[1].saturating_add(dy);
                    for &[dx, dz] in &pts {
                        put(
                            Pass::Shell,
                            base[0].saturating_add(dx),
                            y,
                            base[2].saturating_add(dz),
                            block,
                        );
                    }
                }
            }
            Piece::Stair {
                from,
                to,
                width,
                spiral,
                token,
            } => {
                let block = palette.resolve(biome, token);
                let cells = if spiral {
                    let inner = if width >= 4 { 1 } else { 0 };
                    spiral_stair_cells(from, inner, width.max(2), from[1], to[1])
                } else {
                    straight_stair_cells(from, to, width)
                };
                for [x, y, z] in cells {
                    let w = put(Pass::Shell, x, y, z, block);
                    required_path.insert(w);
                }
            }
            Piece::Fixture { pos, kind, .. } => {
                let w = put(
                    Pass::Fixtures,
                    pos[0],
                    pos[1],
                    pos[2],
                    resolve_fixture(palette, kind),
                );
                protected.insert(w);
                if matches!(kind, FixtureKind::Campfire | FixtureKind::Furnace) {
                    hearths.push(w);
                }
            }
        }
    }
    grid
}

/// 将站点及原语序列编译为按 `16×16×16` 区块分桶、按 6 遍顺序排好的 [`CompiledSite`]。
pub fn compile_site_pieces(
    site: &PlannedSite,
    pieces: &[Piece],
    palette: &BlockPalette,
) -> CompiledSite {
    let mut protected = BTreeSet::new();
    let mut required_path = BTreeSet::new();
    let mut hearths = Vec::new();
    let grid = rasterize_pieces(
        site,
        pieces,
        palette,
        &mut protected,
        &mut required_path,
        &mut hearths,
    );
    bucket_ops(
        site,
        grid.into_iter()
            .map(|(world, (pass, block))| ChunkOp { pass, world, block }),
    )
}
