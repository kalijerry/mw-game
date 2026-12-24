//! 出生点搜索（terrain-generation.md 第 3 节）：固定顺序的候选点，三条检查，
//! 并行检查时仍选序号最小的通过者。

use crate::dispatch::{SerialDispatch, WorkDispatch};
use crate::generator::WorldGen;
use crate::terrain::SEA_LEVEL;
use mw_world::{BlockPos, Chunk, ChunkPos, Coord};
use std::collections::HashMap;
mod check_candidate_ops;
pub use check_candidate_ops::check_candidate;
pub use check_candidate_ops::find_spawn;
pub use check_candidate_ops::find_spawn_with;
pub use check_candidate_ops::find_spawn_with_dispatch;

#[derive(Clone, Debug)]
pub struct SpawnPreset {
    pub spacing: i64,
    pub rings: i64,
    pub patch: i64,
    pub patch_radius: i64,
    pub flat_tolerance: i64,
    pub water_radius: i64,
    pub outcrop_radius: i64,
    pub threads: usize,
}

impl Default for SpawnPreset {
    fn default() -> Self {
        SpawnPreset {
            spacing: 64,
            rings: 4,
            patch: 32,
            patch_radius: 128,
            flat_tolerance: 2,
            water_radius: 64,
            outcrop_radius: 96,
            threads: 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    NoFlatPatch,
    NoStandableCell,
    NoWater,
    NoOutcrop,
    NoSpecialty,
    NoNearOre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub index: usize,
    pub candidate: (i64, i64),
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnFailure {
    pub candidates: usize,
    pub reasons: Vec<(usize, Reject)>,
}

/// 原点，再按圈：第 r 圈从 (−r, −r) 起依次沿 +x、+z、−x、−z，各角只计一次。
pub fn candidates(p: &SpawnPreset) -> Vec<(i64, i64)> {
    let mut v = vec![(0, 0)];
    for r in 1..=p.rings {
        let ring = (-r..r)
            .map(|i| (i, -r))
            .chain((-r..r).map(|j| (r, j)))
            .chain((-r + 1..=r).rev().map(|i| (i, r)))
            .chain((-r + 1..=r).rev().map(|j| (-r, j)));
        v.extend(ring.map(|(i, j)| (i * p.spacing, j * p.spacing)));
    }
    v
}

/// 出生点周围没有树干、树叶的半径（格）。
const CLEARING: i64 = 4;

struct Cache<'a> {
    wg: &'a WorldGen,
    chunks: HashMap<ChunkPos, Chunk>,
}

impl Cache<'_> {
    fn block(&mut self, x: i64, y: i64, z: i64) -> mw_world::BlockId {
        let b = BlockPos::new(x as Coord, y as Coord, z as Coord);
        let wg = self.wg;
        self.chunks
            .entry(b.chunk())
            .or_insert_with(|| wg.chunk(b.chunk()))
            .get(b.local())
    }

    fn standable(&mut self, x: i64, y: i64, z: i64) -> bool {
        let p = &self.wg.palette;
        let feet = self.block(x, y, z);
        let ground = [p.air, p.water, p.leaves, p.log].contains(&feet);
        let air = p.air;
        let flora = |b: mw_world::BlockId| p.decor.is_flora(b);
        // 脚下是实地，头顶留出余量；周围一圈只许矮草，几步之内没有树，落地就有空地。
        !ground
            && (1..=4).all(|d| self.block(x, y + d, z) == air)
            && (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    (1..=3).all(|d| {
                        let b = self.block(x + dx, y + d, z + dz);
                        b == air || (d == 1 && flora(b))
                    })
                })
            })
            && self.clear_of_trees(x, y, z)
    }

    fn clear_of_trees(&mut self, x: i64, y: i64, z: i64) -> bool {
        let p = &self.wg.palette;
        (-CLEARING..=CLEARING).all(|dz| {
            (-CLEARING..=CLEARING)
                .all(|dx| (1..=8).all(|d| !p.is_tree(self.block(x + dx, y + d, z + dz))))
        })
    }
}

fn flat_patches(wg: &WorldGen, c: (i64, i64), p: &SpawnPreset) -> Vec<(i64, i64)> {
    let (n, s) = (p.patch_radius * 2 / 4, p.patch / 4);
    let (x0, z0) = (c.0 - p.patch_radius, c.1 - p.patch_radius);
    let mut agg = vec![(i64::MAX, i64::MIN); (n * n) as usize];
    for bz in 0..n {
        for bx in 0..n {
            let a = &mut agg[(bz * n + bx) as usize];
            for (dz, dx) in (0..4).flat_map(|z| (0..4).map(move |x| (z, x))) {
                let h = wg
                    .height
                    .surface(wg.seed, x0 + bx * 4 + dx, z0 + bz * 4 + dz);
                *a = (a.0.min(h), a.1.max(h));
            }
        }
    }
    let inside = |x: i64, z: i64| (x - c.0).pow(2) + (z - c.1).pow(2) <= p.patch_radius.pow(2);
    let mut found = Vec::new();
    for u in 0..=n - s {
        for v in 0..=n - s {
            let (bx, bz) = (x0 + u * 4, z0 + v * 4);
            let corners = [(0, 0), (p.patch, 0), (0, p.patch), (p.patch, p.patch)];
            if !corners.iter().all(|(dx, dz)| inside(bx + dx, bz + dz)) {
                continue;
            }
            let (lo, hi) = (v..v + s)
                .flat_map(|j| (u..u + s).map(move |i| (i, j)))
                .map(|(i, j)| agg[(j * n + i) as usize])
                .fold((i64::MAX, i64::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
            if lo > SEA_LEVEL && hi - lo <= p.flat_tolerance {
                found.push((bx, bz));
            }
        }
    }
    let mid = |b: &(i64, i64)| (b.0 + p.patch / 2 - c.0).pow(2) + (b.1 + p.patch / 2 - c.1).pow(2);
    found.sort_by_key(|b| (mid(b), b.1, b.0));
    found
}

#[cfg(test)]
mod tests;
