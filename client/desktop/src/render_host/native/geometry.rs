//! 两个长期驻留池。动态网格和静态区块共用布局，上传量分别计数。
use super::{
    abi::Patch,
    pack::{pack_part, PackedChunk},
    pool::{Block, Pool},
};
use mw_scene::voxel::{ChunkMesh, MeshPart};

#[derive(Default, Clone, Copy)]
pub(super) struct Shape {
    pub vertex: Block,
    pub index: Block,
}

impl Shape {
    pub fn fields(self, flags: u32) -> [u32; 4] {
        [self.vertex.start, self.index.start, self.index.len, flags]
    }
}

#[derive(Default)]
pub(super) struct Geometry {
    vertices: Pool,
    indices: Pool,
    pub static_bytes: u64,
    pub moving_bytes: u64,
}

impl Geometry {
    pub fn store(&mut self, m: &MeshPart, moving: bool) -> Shape {
        if m.is_empty() {
            return Shape::default();
        }
        let vertex = self.vertices.store(pack_part(m));
        let index = self.indices.store(m.indices.clone());
        let bytes = u64::from(vertex.len + index.len) * 4;
        if moving {
            self.moving_bytes += bytes;
        } else {
            self.static_bytes += bytes;
        }
        Shape { vertex, index }
    }
    /// 同一拓扑仅写变化的顶点，静止姿态连索引和顶点都不再传输。
    pub fn animate(&mut self, part: &MeshPart, prior: Option<(MeshPart, Shape)>) -> Shape {
        if let Some((old, shape)) = prior {
            if old.indices == part.indices && old.vertices.len() == part.vertices.len() {
                if !part.is_empty() && old.vertices != part.vertices {
                    self.vertices.replace(shape.vertex, pack_part(part));
                    self.moving_bytes += u64::from(shape.vertex.len) * 4;
                }
                return shape;
            }
            self.release(shape);
        }
        self.store(part, true)
    }
    pub fn release(&mut self, s: Shape) {
        self.vertices.release(s.vertex);
        self.indices.release(s.index);
    }
    pub fn can_replace_in_place(old: Option<[Shape; 2]>, mesh: &ChunkMesh, geometry: bool) -> bool {
        let Some(shapes) = old else {
            return false;
        };
        let parts = [&mesh.opaque, &mesh.translucent];
        !geometry
            && shapes.iter().zip(parts).all(|(s, p)| {
                s.vertex.len as usize == 5 * p.vertices.len()
                    && s.index.len as usize == p.indices.len()
            })
    }
    pub fn update_packed(
        &mut self,
        old: Option<[Shape; 2]>,
        packed: PackedChunk,
        in_place: bool,
    ) -> [Shape; 2] {
        let PackedChunk { vertices, indices } = packed;
        if in_place {
            let shapes = old.expect("原地更新需要已有槽位");
            for (shape, verts) in shapes.iter().zip(vertices) {
                self.vertices.replace(shape.vertex, verts);
                self.static_bytes += u64::from(shape.vertex.len) * 4;
            }
            return shapes;
        }
        if let Some(shapes) = old {
            for s in shapes {
                self.release(s);
            }
        }
        let [v0, v1] = vertices;
        let [i0, i1] = indices;
        [self.store_packed(v0, i0), self.store_packed(v1, i1)]
    }
    fn store_packed(&mut self, verts: Vec<u32>, indices: Option<Vec<u32>>) -> Shape {
        let Some(indices) = indices else {
            return Shape::default();
        };
        if verts.is_empty() && indices.is_empty() {
            return Shape::default();
        }
        let vertex = self.vertices.store(verts);
        let index = self.indices.store(indices);
        self.static_bytes += u64::from(vertex.len + index.len) * 4;
        Shape { vertex, index }
    }
    pub fn patches<'a>(&'a self, into: &mut Vec<Patch<'a>>) {
        self.vertices.patches(0, into);
        self.indices.patches(1, into);
    }
    pub fn clear_pending(&mut self) {
        self.vertices.clear_pending();
        self.indices.clear_pending();
        self.static_bytes = 0;
        self.moving_bytes = 0;
    }
}
