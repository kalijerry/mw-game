//! 单列悬跨直接生成外壳，按真实区块边界分段，保留桥底和地面之间的空气。

use crate::Draw;
use glam::DVec3;
use mw_scene::voxel::convert::{to_part, RawVertex};
use mw_scene::voxel::{ChunkMesh, Placement, SpaceId};
use mw_world::{coord, delta, BlockPos, ChunkPos, Coord, Face, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 一片不可变的中景悬跨。宿主须先撤下旧片再复用其绘制编号。
pub struct Relief {
    base: ChunkPos,
    parts: BTreeMap<ChunkPos, (ChunkMesh, bool)>,
}

impl Relief {
    /// 每列给出底格、顶格高度（含）与贴图槽。空片不占绘制编号。
    pub fn new(spans: impl IntoIterator<Item = (BlockPos, Coord, u16)>) -> Option<Self> {
        let columns: BTreeMap<_, _> = spans
            .into_iter()
            .filter(|(p, top, _)| p.y <= *top)
            .map(|(p, top, tile)| ((p.x, p.z), (p.y, top, tile)))
            .collect();
        let mut buffers = BTreeMap::new();
        for (&(x, z), &(bottom, top, tile)) in &columns {
            let mut lo = bottom;
            while lo <= top {
                let at = BlockPos::new(x, lo, z);
                let chunk = at.chunk();
                let hi = top.min(chunk.origin().y + coord(CHUNK_SIZE) - 1);
                let buf = buffers.entry(chunk).or_insert_with(Buffer::default);
                let mut emit = |face, start: Coord, end: Coord| {
                    if start <= end {
                        buf.quad(BlockPos::new(x, start, z), end, face, tile);
                    }
                };
                if lo == bottom {
                    emit(Face::NegY, lo, lo);
                }
                if hi == top {
                    emit(Face::PosY, hi, hi);
                }
                // 在世界坐标里扣掉相邻列覆盖的部分，跨区块也不留下内壁。
                for face in [Face::PosX, Face::NegX, Face::PosZ, Face::NegZ] {
                    let n = at.neighbor(face);
                    if let Some(&(low, high, _)) = columns.get(&(n.x, n.z)) {
                        emit(face, lo, hi.min(low - 1));
                        emit(face, lo.max(high + 1), hi);
                    } else {
                        emit(face, lo, hi);
                    }
                }
                lo = hi + 1;
            }
        }
        let base = *buffers.keys().next()?;
        let parts = buffers
            .into_iter()
            .filter(|(_, b)| !b.indices.is_empty())
            .map(|(c, b)| {
                let mesh = ChunkMesh {
                    key: [c.x - base.x, c.y - base.y, c.z - base.z],
                    revision: 1,
                    opaque: to_part(&b.vertices, &b.indices),
                    ..Default::default()
                };
                (c, (mesh, false))
            })
            .collect();
        Some(Self { base, parts })
    }

    /// 只上传新露出的段，真区块上屏后立即撤下对应段。
    pub fn draw(&mut self, id: SpaceId, drawn: impl Fn(ChunkPos) -> bool) -> Draw {
        let p = self.base.origin();
        let mut out = Draw {
            id,
            place: Placement {
                at: DVec3::new(p.x as f64, p.y as f64, p.z as f64),
                turn: glam::DQuat::IDENTITY,
            },
            hidden: true,
            meshes: Vec::new(),
            removed: Vec::new(),
        };
        for (&chunk, (mesh, shown)) in &mut self.parts {
            let visible = !drawn(chunk);
            if visible && !*shown {
                out.meshes.push(mesh.clone());
            } else if !visible && *shown {
                out.removed.push([
                    delta(chunk.x, self.base.x),
                    delta(chunk.y, self.base.y),
                    delta(chunk.z, self.base.z),
                ]);
            }
            *shown = visible;
            out.hidden &= !visible;
        }
        out
    }
}

#[derive(Default)]
struct Buffer {
    vertices: Vec<RawVertex>,
    indices: Vec<u32>,
}

impl Buffer {
    fn quad(&mut self, at: BlockPos, end: Coord, face: Face, texture: u16) {
        let local = at.local();
        let origin = [local.x, local.y, local.z];
        let (normal, u, v) = face.axes();
        let size = [1, delta(end, at.y) + 1, 1];
        let first = self.vertices.len() as u32;
        for (a, b) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let pos = std::array::from_fn(|i| {
                let step = normal[i].max(0) + u[i] * a + v[i] * b;
                f32::from(origin[i]) + (step * size[i]) as f32
            });
            self.vertices.push(RawVertex {
                pos,
                face: face as u8,
                texture,
                ao: 0,
                sky_light: 255,
                block_light: 0,
                flags: 0,
                uv: [0.; 2],
            });
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
}
