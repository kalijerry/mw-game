//! 默认预设下自然小村的远景轮廓对接 `mw-landmark`。
//!
//! 超出区块流式加载范围的小村通过纯坐标、零区块加载的 [`mw_hamlet::sites_in`] 查询，
//! 再用填实屋子内部的 [`mw_hamlet::silhouette_cells`] 交由 [`Landmarks`] 建两档粗网格并按
//! 已上屏的真区块逐段让开。不改变村子的选址与真实方块布局。

use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_hamlet::{silhouette_cells, sites_in, Site, BLOCKS};
use mw_landmark::{Cells, Landmarks, Name};
use mw_stream::ChunkStreamer;
use mw_world::{BlockPos, BlockRegistry, Coord, Registry};
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::versioning::DEFAULT_PRESET;
use std::collections::BTreeMap;

/// 与 `spaces::landmark`（`3 << 30`）及 `frontier_landmarks`（`+ (1 << 28)`）编号段错开。
const HAMLET_FIRST_ID: u32 = (3 << 30) + (2 << 28);
/// 相机水平移动至少这么多格才重新查询附近小村。
const REFRESH_STEP: i64 = 64;
/// 远景小村查询半径上下限（格）。
const MIN_QUERY_RADIUS: i64 = 256;
const MAX_QUERY_RADIUS: i64 = 1024;
const SITE_LABEL: &str = "hamlet";

/// 把一座小村的远景轮廓转换成 `mw-landmark` 的世界坐标方块清单。
pub(crate) fn hamlet_cells(site: &Site, registry: &Registry) -> Cells {
    let ids: Vec<_> = BLOCKS.iter().map(|n| registry.lookup(n)).collect();
    silhouette_cells(site)
        .into_iter()
        .filter_map(|([x, y, z], cell)| {
            let id = ids.get(cell as usize).copied().flatten()?;
            Some((BlockPos::new(x as Coord, y as Coord, z as Coord), id))
        })
        .collect()
}

/// 持有默认预设主世界小村远景的 `Landmarks` 实例与轻量选址缓存。
#[derive(Default)]
pub(crate) struct HamletLandmarks {
    landmarks: Option<Landmarks>,
    last_key: Option<(i64, i64, i64, i64)>,
    sites: BTreeMap<Name, Site>,
}

impl HamletLandmarks {
    pub(crate) fn withdraw(&mut self) -> Vec<mw_scene::voxel::SpaceId> {
        self.landmarks
            .as_mut()
            .map_or_else(Vec::new, Landmarks::withdraw)
    }

    pub(crate) fn reach(&self, eye: glam::DVec3, sight: f32) -> f32 {
        self.landmarks.as_ref().map_or(0.0, |l| l.reach(eye, sight))
    }

    fn refresh(&mut self, seed: i64, center: [i64; 2], radius: i64) {
        if let Some((ls, lx, lz, lr)) = self.last_key {
            let moved = (center[0] - lx).abs().max((center[1] - lz).abs());
            if ls == seed && moved < REFRESH_STEP && lr >= radius {
                return;
            }
        }
        self.last_key = Some((seed, center[0], center[1], radius));
        let terrain = LayeredTerrain::default();
        let min = [center[0] - radius, center[1] - radius];
        let max = [center[0] + radius, center[1] + radius];
        self.sites.clear();
        for site in sites_in(seed, &terrain, min, max) {
            let pos = BlockPos::new(site.x as Coord, site.y as Coord, site.z as Coord);
            self.sites.insert((SITE_LABEL, pos), site);
        }
    }
}

impl SpaceHost {
    pub(crate) fn hamlet_reach(&self, eye: glam::DVec3) -> f32 {
        self.hamlets.reach(eye, self.outlook.sight)
    }

    /// 仅在默认预设主世界下把远景小村轮廓接入 `mw-landmark`。
    pub(crate) fn paint_hamlets(
        &mut self,
        seed: Option<i64>,
        streamer: &ChunkStreamer,
        out: &mut SpaceDraws,
    ) {
        let Some(seed) = seed else {
            return;
        };
        let eye = self.outlook.eye;
        let sight = self.outlook.sight;
        let radius = (sight as i64).clamp(MIN_QUERY_RADIUS, MAX_QUERY_RADIUS);
        let center = [eye.x.floor() as i64, eye.z.floor() as i64];
        self.hamlets.refresh(seed, center, radius);
        if self.hamlets.landmarks.is_none() {
            let (Some(registry), Some(slots)) = (&self.registry, self.painter.slots()) else {
                return;
            };
            if self.hamlets.sites.is_empty() {
                return;
            }
            self.hamlets.landmarks = Some(Landmarks::new(
                registry.clone(),
                slots.clone(),
                HAMLET_FIRST_ID,
            ));
        }
        let Some(all) = &mut self.hamlets.landmarks else {
            return;
        };
        let wanted: Vec<Name> = self.hamlets.sites.keys().copied().collect();
        let sites = &self.hamlets.sites;
        all.follow(&wanted, |name| {
            let site = sites.get(name).copied();
            move |registry: &Registry| site.map_or_else(Cells::new, |s| hamlet_cells(&s, registry))
        });
        out.gone.extend(all.take_gone());
        let draws = all.frame(eye, sight, |c| streamer.draws(c));
        out.frames.extend(draws.into_iter().map(|d| SpaceFrame {
            id: d.id,
            place: d.place,
            cut: false,
            hidden: d.hidden,
            bend: None,
            meshes: d.meshes,
            removed: d.removed,
        }));
    }
}

impl VoxelGame {
    pub(super) fn hamlet_seed(&self) -> Option<i64> {
        let main = self.active_dimension().is_main();
        if !main {
            return None;
        }
        if let Some(edits) = &self.remote_edits {
            return edits
                .far
                .filter(|&(_, version, flat)| !flat && matches!(version, 1 | 2))
                .map(|(seed, _, _)| seed);
        }
        let usual =
            self.generator.preset == DEFAULT_PRESET && matches!(self.generator.version, 1 | 2);
        usual.then(|| self.seed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_hamlet::{block_at, CELL, RADIUS};
    use mw_world::{
        BlockDef, Chunk, ChunkMesher, ChunkPos, FloodLight, LightEngine, LodMesher, World, AIR,
    };
    use mw_worldgen::Palette;
    use std::collections::BTreeSet;

    fn test_registry() -> Registry {
        let mut reg = Registry::new();
        Palette::register(&mut reg).unwrap();
        for name in BLOCKS.into_iter().skip(1) {
            if reg.lookup(name).is_none() {
                reg.register(BlockDef::solid(name, 1)).unwrap();
            }
        }
        reg
    }

    fn mesh_bounds(
        reg: &Registry,
        cells: &[(BlockPos, mw_world::BlockId)],
        step: i32,
    ) -> (usize, f32, f32) {
        let own: BTreeSet<ChunkPos> = cells.iter().map(|(p, _)| p.chunk()).collect();
        let mut world = World::new();
        for c in own
            .iter()
            .flat_map(|c| {
                let c = *c;
                (0..27).map(move |i| {
                    ChunkPos::new(c.x + i % 3 - 1, c.y + i / 3 % 3 - 1, c.z + i / 9 - 1)
                })
            })
            .collect::<BTreeSet<_>>()
        {
            world.insert_chunk(c, Chunk::filled(AIR));
        }
        for &(p, id) in cells {
            world.set_block_with(p, id, reg);
        }
        FloodLight.update(&mut world, reg);
        let mesher = LodMesher::new(step);
        let (mut quads, mut min_y, mut max_y) = (0usize, f32::INFINITY, f32::NEG_INFINITY);
        for c in own {
            let m = mesher.mesh(&world, reg, c);
            let oy = c.origin().y as f32;
            for part in [&m.opaque, &m.translucent] {
                quads += part.indices.len() / 6;
                for v in &part.vertices {
                    let y = oy + v.pos[1];
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        (quads, min_y, max_y)
    }

    #[test]
    fn silhouette_survives_coarse_lod_and_stays_in_site_bounds() {
        let reg = test_registry();
        let terrain = LayeredTerrain::default();
        let r = 3 * CELL;
        let site = sites_in(2026, &terrain, [-r, -r], [r, r])[0];
        let cells = hamlet_cells(&site, &reg);
        assert!(!cells.is_empty());
        for (p, id) in &cells {
            assert!((p.x - site.x).abs() <= RADIUS);
            assert!((p.z - site.z).abs() <= RADIUS);
            assert!((site.y - 3..=site.y + 5).contains(&p.y));
            assert_ne!(*id, AIR);
        }
        let ids: Vec<_> = BLOCKS.iter().map(|n| reg.lookup(n)).collect();
        let mut real_cells = Vec::new();
        for dy in -3..=5 {
            for dz in -RADIUS..=RADIUS {
                for dx in -RADIUS..=RADIUS {
                    let (x, y, z) = (site.x + dx, site.y + dy, site.z + dz);
                    if let Some(c) = block_at(&site, x, y, z) {
                        if c != mw_hamlet::Cell::Air {
                            real_cells.push((BlockPos::new(x, y, z), ids[c as usize].unwrap()));
                        }
                    }
                }
            }
        }
        let (q1, _, max1) = mesh_bounds(&reg, &real_cells, 1);
        let (q2, _, max2) = mesh_bounds(&reg, &cells, 2);
        let (q4, _, max4) = mesh_bounds(&reg, &cells, 4);
        assert!(q1 > 0 && q2 > 0 && q4 > 0);
        // 屋顶高度在 step=2 与 step=4 下仍能明显高出地面（s.y + 1）。
        assert!(
            max2 >= (site.y + 5) as f32,
            "step=2 max_y={max2} vs real={max1}"
        );
        assert!(
            max4 >= (site.y + 5) as f32,
            "step=4 max_y={max4} vs real={max1}"
        );
        assert!(
            (max2 - max1).abs() <= 2.0,
            "step=2 max_y={max2} vs real={max1}"
        );
    }

    #[test]
    fn none_seed_does_not_initialize_hamlet_landmarks() {
        let mut hl = HamletLandmarks::default();
        assert!(hl.landmarks.is_none());
        assert_eq!(hl.reach(glam::DVec3::ZERO, 512.0), 0.0);
        assert!(hl.withdraw().is_empty());
    }
}
