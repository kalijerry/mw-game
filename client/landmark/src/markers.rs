//! 区块交接带的方块实体亮标。只按加载、替换、卸载和格子变更更新索引。
use crate::{detail, Draw, Relief};
use glam::DVec3;
use mw_scene::voxel::{vertex::flags, SpaceId};
use mw_stream::SlotMap;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Face, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

const FIRST: u32 = (3 << 30) + (3 << 28) + (1 << 26);
const LIMIT: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Beam,
    Store,
    Station,
}

fn kind(name: &str) -> Option<Kind> {
    let short = name.rsplit(':').next()?.split('[').next()?;
    match short {
        "beacon" | "team_beacon" | "voyage_beacon" | "void_city_beacon" | "void_dock_beacon" => {
            Some(Kind::Beam)
        }
        "storage_array_controller" | "warehouse" => Some(Kind::Store),
        "workbench" | "chest" | "barrel" | "storage" | "storage_array" | "furnace"
        | "workstation" => Some(Kind::Station),
        n if n.ends_with("_chest") || n.ends_with("_workbench") => Some(Kind::Station),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Mark {
    at: BlockPos,
    high: Coord,
    texture: u32,
}

// 每个 8×8 象限保留一束最高的光柱或一簇工位。不会把满箱子的仓库变成一片光柱。
fn collect(
    pos: ChunkPos,
    chunk: &Chunk,
    kinds: &[Option<Kind>],
    registry: &dyn BlockRegistry,
) -> Vec<Mark> {
    let find = |id: BlockId| kinds.get(id.0 as usize).copied().flatten();
    if !chunk.palette().iter().any(|&id| find(id).is_some()) {
        return Vec::new();
    }
    let mut best: [Option<Mark>; 4] = [None; 4];
    let mut counts = [0usize; 4];
    let origin = pos.origin();
    for (local, id) in chunk.iter() {
        let Some(k) = find(id) else { continue };
        let i = usize::from(local.x / 8 + 2 * (local.z / 8));
        let height = match k {
            Kind::Beam => 48,
            Kind::Store => 5,
            Kind::Station => 3,
        };
        counts[i] += 1;
        let at = BlockPos::new(
            origin.x + Coord::from(local.x),
            origin.y + Coord::from(local.y),
            origin.z + Coord::from(local.z),
        );
        if best[i].is_some_and(|old| (old.high, old.at.y) >= (height, at.y)) {
            continue;
        }
        if let Some(d) = registry.def(id) {
            best[i] = Some(Mark {
                at,
                high: height,
                texture: d.textures[Face::PosY as usize],
            });
        }
    }
    best.into_iter()
        .zip(counts)
        .filter_map(|(mark, n)| mark.filter(|m| m.high > 3 || n >= 4))
        .collect()
}

struct Site {
    marks: Vec<Mark>,
    id: SpaceId,
    mesh: Option<Relief>,
    distant: bool,
}

impl Site {
    fn range(&self, eye: DVec3, sight: f32) -> f32 {
        self.marks
            .iter()
            .map(|m| {
                let p = DVec3::new(m.at.x as f64, m.at.y as f64, m.at.z as f64);
                let end = p + DVec3::new(1., m.high as f64, 1.);
                let nearest = eye.distance(eye.clamp(p, end)) as f32;
                if detail::seen(nearest, m.high as f32, sight) {
                    (eye - p).abs().max((eye - end).abs()).length() as f32
                } else {
                    0.
                }
            })
            .fold(0., f32::max)
            .min(sight)
    }
}

/// 每个维度独占的地标索引。世界卸载后仅保留刚越过真区块视距的亮标摘要。
#[derive(Default)]
pub struct Markers {
    kinds: Vec<Option<Kind>>,
    sites: BTreeMap<ChunkPos, Site>,
    gone: BTreeSet<SpaceId>,
    free: Vec<SpaceId>,
}

impl Markers {
    /// 先用调色板筛掉天然区块。只在可能改变地标时扫描发生变化的区块。
    /// `beyond` 限定因离开加载范围而卸载的区块，视野内撤销的内容立即清理。
    pub fn observe(
        &mut self,
        world: &World,
        registry: &dyn BlockRegistry,
        events: &[WorldEvent],
        beyond: impl Fn(ChunkPos) -> bool,
    ) {
        if self.kinds.len() != registry.len() {
            self.kinds = (0..registry.len())
                .map(|i| registry.def(BlockId(i as u32)).and_then(|d| kind(&d.name)))
                .collect();
        }
        let relevant = |id: BlockId| self.kinds.get(id.0 as usize).is_some_and(Option::is_some);
        // 同一帧拆掉后又卸载，宁可忘掉这块，也不能把已拆的信标留在原地。
        let mut changed = BTreeMap::new();
        for &event in events {
            match event {
                WorldEvent::ChunkLoaded(pos)
                    if self.sites.contains_key(&pos)
                        || world
                            .chunk(pos)
                            .is_some_and(|c| c.palette().iter().any(|&id| relevant(id))) =>
                {
                    changed.insert(pos, true);
                }
                WorldEvent::ChunkUnloaded(pos) if self.sites.contains_key(&pos) => {
                    changed.entry(pos).or_insert(false);
                }
                WorldEvent::BlockChanged { pos, old, new } if relevant(old) || relevant(new) => {
                    changed.insert(pos.chunk(), true);
                }
                _ => {}
            }
        }
        for (pos, modified) in changed {
            if !modified && !world.is_loaded(pos) && beyond(pos) {
                if let Some(site) = self.sites.get_mut(&pos) {
                    site.distant = true;
                }
                continue;
            }
            let marks = world
                .chunk(pos)
                .filter(|_| world.is_loaded(pos))
                .map_or_else(Vec::new, |c| collect(pos, c, &self.kinds, registry));
            if let Some(site) = self.sites.get_mut(&pos) {
                if site.marks == marks {
                    site.distant = false;
                    continue;
                }
            }
            if let Some(old) = self.sites.remove(&pos) {
                if old.mesh.is_some() {
                    self.gone.insert(old.id);
                }
                self.free.push(old.id);
            }
            if !marks.is_empty() && self.sites.len() < LIMIT {
                let id = self
                    .free
                    .pop()
                    .unwrap_or(SpaceId(FIRST + self.sites.len() as u32));
                self.sites.insert(
                    pos,
                    Site {
                        marks,
                        id,
                        mesh: None,
                        distant: false,
                    },
                );
            }
        }
    }

    /// 记忆中的地标不跨维度，不跨雾外。已上屏的地标同步回收空间编号。
    fn forget(&mut self, keep: impl Fn(&Site) -> bool) {
        self.sites.retain(|_, site| {
            if !site.distant || keep(site) {
                return true;
            }
            if site.mesh.is_some() {
                self.gone.insert(site.id);
            }
            self.free.push(site.id);
            false
        });
    }

    /// 移除在外面的网格。维度切回时只从仍然加载的索引重建。
    pub fn withdraw(&mut self) -> Vec<SpaceId> {
        self.forget(|_| false);
        for s in self.sites.values_mut() {
            if s.mesh.take().is_some() {
                self.gone.insert(s.id);
            }
        }
        self.take_gone()
    }

    /// 取走本帧待撤的空间编号。
    pub fn take_gone(&mut self) -> Vec<SpaceId> {
        std::mem::take(&mut self.gone).into_iter().collect()
    }

    /// 最近点在雾内的亮标所需的裁剪距离。
    pub fn reach(&self, eye: DVec3, sight: f32) -> f32 {
        self.sites
            .values()
            .map(|s| s.range(eye, sight))
            .fold(0., f32::max)
    }

    /// 真网格上屏或移出可见范围时立即撤掉整束亮标。未变化的段不重传。
    pub fn frame(
        &mut self,
        eye: DVec3,
        sight: f32,
        slots: &SlotMap,
        drawn: impl Fn(ChunkPos) -> bool,
    ) -> Vec<Draw> {
        let mut out = Vec::new();
        self.forget(|s| s.range(eye, sight) > 0.);
        for (&pos, site) in &mut self.sites {
            if drawn(pos) || site.range(eye, sight) <= 0. {
                if site.mesh.take().is_some() {
                    self.gone.insert(site.id);
                }
                continue;
            }
            if site.mesh.is_none() {
                let columns = site.marks.iter().map(|mark| {
                    let last = mark.at.y + mark.high - 1;
                    (mark.at, last, slots(mark.texture))
                });
                site.mesh = Relief::new(columns);
            }
            if let Some(mesh) = &mut site.mesh {
                let mut draw = mesh.draw(site.id, &drawn);
                for m in &mut draw.meshes {
                    for v in &mut m.opaque.vertices {
                        v.flags |= flags::EMISSIVE;
                        v.block_light = 255;
                    }
                }
                out.push(draw);
            }
        }
        out
    }
}
