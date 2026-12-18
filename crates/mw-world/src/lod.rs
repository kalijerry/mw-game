//! 远处区块的粗网格：把 `step`³ 个方块并成一个粗格，让远景用很少的面也能看出地形轮廓。
//!
//! 粗格取格内出现最多的可见方块；粗格之间按与细网格相同的规则剔除面。
//! 输出的坐标与细网格一致（相对区块原点，单位为方块），渲染器无需区分。
//! 粗网格不算环境遮蔽，也不画植物摆动和不规则形状，近处换回细网格即可。

use std::collections::HashMap;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::face::{emit_quad, FaceInfo};
use crate::mesh::{ChunkMesh, ChunkMesher, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};
use crate::world::BlockAccess;

/// 粗网格生成器。`step` 必须是能整除区块边长的 2 的幂（2、4、8）；1 等价于不合并。
#[derive(Clone, Copy, Debug)]
pub struct LodMesher {
    step: i32,
}

impl LodMesher {
    /// 创建生成器；`step` 超出范围时取最接近的合法值。
    pub fn new(step: i32) -> LodMesher {
        let s = step.clamp(1, CHUNK_SIZE);
        LodMesher {
            step: 1 << (31 - (s as u32).leading_zeros()),
        }
    }

    pub fn step(&self) -> i32 {
        self.step
    }

    /// 粗格的代表方块：格内出现最多的可见方块，同数取编号小的；全是空气则为空气。
    fn cell_block(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cell: [i32; 3],
    ) -> BlockId {
        let s = self.step;
        let mut counts: HashMap<BlockId, u32> = HashMap::new();
        for dy in 0..s {
            for dz in 0..s {
                for dx in 0..s {
                    let p = BlockPos::new(cell[0] * s + dx, cell[1] * s + dy, cell[2] * s + dz);
                    let id = world.block(p).unwrap_or(AIR);
                    if registry.is_visible(id) {
                        *counts.entry(id).or_insert(0) += 1;
                    }
                }
            }
        }
        counts
            .into_iter()
            .max_by_key(|&(id, n)| (n, std::cmp::Reverse(id.0)))
            .map_or(AIR, |(id, _)| id)
    }
}

impl Default for LodMesher {
    fn default() -> Self {
        LodMesher::new(4)
    }
}

impl ChunkMesher for LodMesher {
    fn mesh(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> ChunkMesh {
        let s = self.step;
        let n = CHUNK_SIZE / s;
        let o = chunk.origin();
        let base = [o.x.div_euclid(s), o.y.div_euclid(s), o.z.div_euclid(s)];
        let mut out = ChunkMesh::default();
        for cy in 0..n {
            for cz in 0..n {
                for cx in 0..n {
                    let local = [cx, cy, cz];
                    let cell = [base[0] + cx, base[1] + cy, base[2] + cz];
                    let id = self.cell_block(world, registry, cell);
                    if id == AIR {
                        continue;
                    }
                    for face in Face::ALL {
                        let (nv, _, _) = face.axes();
                        let nb = [cell[0] + nv[0], cell[1] + nv[1], cell[2] + nv[2]];
                        let nid = self.cell_block(world, registry, nb);
                        let hidden =
                            registry.is_opaque(nid) || (registry.is_translucent(id) && nid == id);
                        if hidden {
                            continue;
                        }
                        let info = face_info(world, registry, id, cell, face, s);
                        let target = if registry.is_translucent(id) {
                            &mut out.translucent
                        } else {
                            &mut out.opaque
                        };
                        let first = target.vertices.len();
                        emit_quad(target, local, face, &info, 1, 1);
                        for v in &mut target.vertices[first..] {
                            v.pos = v.pos.map(|c| c * s as f32);
                            v.uv = v.uv.map(|c| c * s as f32);
                        }
                    }
                }
            }
        }
        out
    }
}

/// 粗格某个面的属性：光照取面外侧一格的中心位置。
fn face_info(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    face: Face,
    s: i32,
) -> FaceInfo {
    let (nv, _, _) = face.axes();
    let mut p = [0; 3];
    for a in 0..3 {
        p[a] = match nv[a] {
            1 => cell[a] * s + s,
            -1 => cell[a] * s - 1,
            _ => cell[a] * s + s / 2,
        };
    }
    let light = world.light(BlockPos::new(p[0], p[1], p[2]));
    let (sky, block) = (light.sky * 17, light.block * 17);
    let mut flags = 0;
    if registry.emission(id) > 0 {
        flags |= FLAG_EMISSIVE;
    }
    if registry.is_liquid(id) && face == Face::PosY {
        flags |= FLAG_LIQUID_SURFACE;
    }
    let fi = Face::ALL.iter().position(|&f| f == face).unwrap();
    FaceInfo {
        texture: registry.def(id).map_or(0, |d| d.textures[fi]),
        flags,
        ao: [0; 4],
        sky: [sky; 4],
        block: [block; 4],
    }
}
