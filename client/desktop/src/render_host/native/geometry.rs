//! 两个长期驻留池。动态网格和静态区块共用布局，上传量分别计数。
use super::{
    abi::Patch,
    pool::{words, Block, Pool},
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

fn pack(part: &MeshPart) -> Vec<u32> {
    let mut packed = Vec::with_capacity(part.vertices.len() * 5);
    for v in &part.vertices {
        packed.extend(words(&v.to_bytes()));
    }
    packed
}

impl Geometry {
    pub fn store(&mut self, m: &MeshPart, moving: bool) -> Shape {
        if m.is_empty() {
            return Shape::default();
        }
        let vertex = self.vertices.store(pack(m));
        let index = self.indices.store(m.indices.clone());
        let bytes = u64::from(vertex.len + index.len) * 4;
        if moving {
            self.moving_bytes += bytes;
        } else {
            self.static_bytes += bytes;
        }
        Shape { vertex, index }
    }
    pub fn release(&mut self, s: Shape) {
        self.vertices.release(s.vertex);
        self.indices.release(s.index);
    }
    pub fn update(
        &mut self,
        mesh: &ChunkMesh,
        old: Option<[Shape; 2]>,
        geometry: bool,
    ) -> [Shape; 2] {
        let parts = [&mesh.opaque, &mesh.translucent];
        if let Some(shapes) = old {
            if !geometry
                && shapes.iter().zip(parts).all(|(s, p)| {
                    s.vertex.len as usize == 5 * p.vertices.len()
                        && s.index.len as usize == p.indices.len()
                })
            {
                for (shape, part) in shapes.iter().zip(parts) {
                    self.vertices.replace(shape.vertex, pack(part));
                    self.static_bytes += u64::from(shape.vertex.len) * 4;
                }
                return shapes;
            }
            for s in shapes {
                self.release(s);
            }
        }
        parts.map(|p| self.store(p, false))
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
