//! 附着空间重力下落体渲染：复用既有 `SpaceDraws` / `SpaceFrame { bend: None }`，零后端改动、零闪烁。

use crate::spaces::draw::{placement, SpaceDraws, SpaceFrame};
use crate::spaces::SpaceHost;
use mw_motion::Time;
use mw_scene::voxel::{ChunkMesh, Placement, SpaceId};
use mw_space::{Grid, Placed};
use mw_space_fall::FallingBody;
use mw_space_store::SpaceKey;
use mw_stream::{mesh_part, SlotMap};
use mw_world::{
    coord, BlockAccess, BlockId, BlockPos, ChunkMesher, ChunkPos, Coord, GreedyMesher, Light,
    Registry, World, AIR,
};
use std::collections::{BTreeMap, BTreeSet};

/// 独立渲染编号段（`1 << 30 .. 1 << 31`），严格避开存盘空间、斜环（`1 << 31`）与巨构远景（`3 << 30`）。
const FALL_ID_BASE: u32 = 1 << 30;
const FALL_ID_MASK: u32 = (1 << 30) - 1;
/// 落定或离舱后再多保留几帧网格，等待宿主空间重网格上传，避免一帧闪烁。
const LINGER: u8 = 2;

pub(super) fn fall_space_id(body_id: u64) -> SpaceId {
    SpaceId(FALL_ID_BASE | ((body_id as u32) & FALL_ID_MASK))
}

struct DrawnFall {
    id: SpaceId,
    place: Placement,
    linger: u8,
}

#[derive(Default)]
pub(super) struct FallPainter {
    drawn: BTreeMap<u64, DrawnFall>,
    revision: u64,
}

impl FallPainter {
    pub(super) fn withdraw(&mut self) -> Vec<SpaceId> {
        std::mem::take(&mut self.drawn)
            .into_values()
            .map(|d| d.id)
            .collect()
    }
}

/// 将单个下落体的方块成员包装为 [`BlockAccess`]，复用标准 `GreedyMesher` 生成体素网格。
struct BodyMeshWorld {
    cells: BTreeMap<BlockPos, BlockId>,
    light: Light,
}

impl BlockAccess for BodyMeshWorld {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        Some(self.cells.get(&p).copied().unwrap_or(AIR))
    }

    fn light(&self, _p: BlockPos) -> Light {
        self.light
    }
}

fn body_chunks(body: &FallingBody) -> BTreeSet<ChunkPos> {
    body.cells
        .iter()
        .map(|c| BlockPos::new(coord(c.offset[0]), coord(c.offset[1]), coord(c.offset[2])).chunk())
        .collect()
}

fn build_body_meshes(
    body: &FallingBody,
    registry: &Registry,
    slots: &SlotMap,
    light: Light,
    revision: &mut u64,
) -> Vec<ChunkMesh> {
    let cells: BTreeMap<BlockPos, BlockId> = body
        .cells
        .iter()
        .map(|c| {
            (
                BlockPos::new(coord(c.offset[0]), coord(c.offset[1]), coord(c.offset[2])),
                c.block,
            )
        })
        .collect();
    let world = BodyMeshWorld { cells, light };
    let mut out = Vec::new();
    for c in body_chunks(body) {
        let mut mesh = GreedyMesher.mesh(&world, registry, c);
        GreedyMesher.decorate(c, &mut mesh);
        let opaque = mesh_part(&mesh.opaque, &**slots, None);
        let translucent = mesh_part(&mesh.translucent, &**slots, None);
        if opaque.is_empty() && translucent.is_empty() {
            continue;
        }
        *revision += 1;
        out.push(ChunkMesh {
            key: [i64::from(c.x), i64::from(c.y), i64::from(c.z)],
            revision: *revision,
            opaque,
            translucent,
            lamps: Vec::new(),
        });
    }
    out
}

impl SpaceHost {
    /// 获取宿主空间渲染时刻的姿态（载具用 `shown`，大环用 `rig.pose(now_ms)`），保证下落体贴合画面。
    fn shown_placed(&self, key: SpaceKey) -> Option<Placed> {
        let space = self.spaces.get(key)?;
        if let Some(&id) = self.ids.get(&key) {
            let now = Time::from_ms(i64::try_from(self.now_ms).unwrap_or(i64::MAX));
            return Some(Placed {
                grid: Grid::Ring(mw_space_walk::ring_shape_of(space)),
                pose: self.rig.pose(id, now)?,
            });
        }
        Some(Placed {
            grid: Grid::Straight,
            pose: self.yard.as_ref()?.fleet.shown(key)?,
        })
    }

    /// 将当前维度的全部空间下落体输出为 [`SpaceFrame`]，接入 `VoxelGame::space_draws`。
    pub(in crate::spaces) fn paint_space_falls(&mut self, world: &World, out: &mut SpaceDraws) {
        let (Some(slots), Some(registry)) = (self.painter.slots().cloned(), self.registry.clone())
        else {
            return;
        };
        let active: Vec<FallingBody> = if self.told.is_some() {
            self.fall.remote_bodies()
        } else {
            self.fall.sim.bodies().cloned().collect()
        };
        let active_ids: BTreeSet<u64> = active.iter().map(|b| b.id).collect();
        let mut placements: Vec<(FallingBody, Placement, Light)> = Vec::with_capacity(active.len());
        for body in active {
            let Some(host_placed) = self.shown_placed(body.host) else {
                continue;
            };
            let pose = body.world_pose(&host_placed);
            let place = placement(&pose);
            let light = self
                .cell_light(
                    body.host,
                    BlockPos::new(
                        body.pos[0].floor() as Coord,
                        body.pos[1].floor() as Coord,
                        body.pos[2].floor() as Coord,
                    ),
                )
                .unwrap_or_else(|| {
                    let wp = BlockPos::new(
                        pose.at[0].floor() as Coord,
                        pose.at[1].floor() as Coord,
                        pose.at[2].floor() as Coord,
                    );
                    world.light(wp)
                });
            placements.push((body, place, light));
        }

        let painter = &mut self.fall.painter;
        for (body, place, light) in placements {
            let id = fall_space_id(body.id);
            let fresh = !painter.drawn.contains_key(&body.id);
            let entry = painter.drawn.entry(body.id).or_insert(DrawnFall {
                id,
                place,
                linger: LINGER,
            });
            entry.place = place;
            entry.linger = LINGER;
            let meshes = if fresh {
                build_body_meshes(&body, &registry, &slots, light, &mut painter.revision)
            } else {
                Vec::new()
            };
            out.frames.push(SpaceFrame {
                id,
                place,
                cut: fresh,
                hidden: false,
                bend: None,
                meshes,
                removed: Vec::new(),
            });
        }

        painter.drawn.retain(|body_id, d| {
            if active_ids.contains(body_id) {
                return true;
            }
            d.linger = d.linger.saturating_sub(1);
            if d.linger == 0 {
                out.gone.push(d.id);
            } else {
                out.frames.push(SpaceFrame {
                    id: d.id,
                    place: d.place,
                    cut: false,
                    hidden: false,
                    bend: None,
                    meshes: Vec::new(),
                    removed: Vec::new(),
                });
            }
            d.linger > 0
        });
    }
}
