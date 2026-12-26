//! 网格化：把区块变成纯顶点数据，不含任何图形库类型。

use std::cell::RefCell;

use crate::block::BlockRegistry;
use crate::bushy::mesh_bushy;
use crate::coords::{ChunkPos, Face, CHUNK_SIZE};
use crate::cover::mesh_cover;
use crate::cull::{FaceRows, Masks, S};
use crate::face::{emit_quad, Sampler};
use crate::face_buf::NeighborBuf;
use crate::finish::MeshDetail;
use crate::greedy::{Layer, BLANK};
use crate::look::Look;
use crate::shade::LightSums;
use crate::special::mesh_special;
use crate::tint::{TintField, TintScratch};
use crate::world::BlockAccess;

pub(crate) struct SamplerBuf {
    pub(crate) buf: NeighborBuf,
    pub(crate) looks: Vec<Look>,
    pub(crate) masks: Masks,
    pub(crate) tint: TintField,
}

impl SamplerBuf {
    pub(crate) fn new() -> Self {
        Self {
            buf: NeighborBuf::empty(),
            looks: Vec::new(),
            masks: Masks::empty(),
            tint: TintField::default(),
        }
    }
}

/// 网格化可复用工作缓冲：跨区块保留邻域、位图、光照和、光色与合并层数组，避免重复堆分配。
pub struct MeshScratch {
    sampler: Option<SamplerBuf>,
    pub(crate) tint_scratch: TintScratch,
    pub(crate) sums: LightSums,
    pub(crate) exposed: Box<[FaceRows; 6]>,
    pub(crate) cells: Box<Layer>,
}

impl Default for MeshScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshScratch {
    /// 创建一组可复用的空网格化工作缓冲。
    pub fn new() -> Self {
        Self {
            sampler: Some(SamplerBuf::new()),
            tint_scratch: TintScratch::default(),
            sums: LightSums::empty(),
            exposed: Box::new([[[0; S]; S]; 6]),
            cells: Box::new([[BLANK; S]; S]),
        }
    }

    pub(crate) fn take_sampler(&mut self) -> SamplerBuf {
        self.sampler.take().unwrap_or_else(SamplerBuf::new)
    }

    pub(crate) fn put_sampler(&mut self, sb: SamplerBuf) {
        self.sampler = Some(sb);
    }
}

thread_local! {
    static MESH_SCRATCH: RefCell<MeshScratch> = RefCell::new(MeshScratch::new());
}

/// 在当前线程的复用工作缓冲上执行网格化；若发生重入则退回临时缓冲。
pub(crate) fn with_mesh_scratch<R>(f: impl FnOnce(&mut MeshScratch) -> R) -> R {
    MESH_SCRATCH.with(|cell| match cell.try_borrow_mut() {
        Ok(mut scratch) => f(&mut scratch),
        Err(_) => {
            let mut local = MeshScratch::new();
            f(&mut local)
        }
    })
}

/// 顶点标志：随风摆动（植物）。
pub const FLAG_WAVING: u8 = 1;
/// 顶点标志：液体上表面。
pub const FLAG_LIQUID_SURFACE: u8 = 2;
/// 顶点标志：自发光方块，不受环境明暗影响。
pub const FLAG_EMISSIVE: u8 = 4;
/// 倾斜盒面的 `uv` 已按倾斜前的位置和面的朝向取好，按每格 32 步保留。
pub const FLAG_FINE_UV: u8 = 8;
/// 顶点标志：叶簇这类不贴着方块面的贴片，随风摆动。`uv` 以整张贴图为 1，渲染器直接用，不按位置推算。
///
/// 标志只有六位，16 与水色共用；水不会随风摆动，所以叶簇固定带上 [`FLAG_WAVING`]，两位都在才算。
///
/// 贴图循环平铺，`uv` 的整数部分空出来记种类：草片记在 u 上，见 `cover`；花瓣的 v 从 1 起；叶簇都是 0。
pub const FLAG_CARD: u8 = 16 | FLAG_WAVING;
/// 顶点标志：火苗面片。形状和颜色由着色器按时间算，`uv` 的整数部分是这团火苗在方块里的序号。
///
/// 32 与水色共用；液体不会同时是火苗，所以固定带上 [`FLAG_EMISSIVE`] 且没有 [`FLAG_LIQUID_SURFACE`]。
pub const FLAG_FLAME: u8 = 32 | FLAG_EMISSIVE;
/// 顶点标志：夹在两格树叶之间的面。渲染器可以不画它，树冠就只剩外壳，从孔里看得穿；照画也不错。
///
/// 32 单独出现才算：带 [`FLAG_EMISSIVE`] 的是火苗，带 [`FLAG_LIQUID_SURFACE`] 的是水色。会发光的树叶不标。
pub const FLAG_INNER_LEAF: u8 = 32;
/// 水色下标在顶点标志里的起始位（占两位，0 为贴图原色）。8 已被细分盒体占用。
pub const WATER_TONE_SHIFT: u8 = 4;

/// 顶点。位置为相对区块原点的局部坐标，渲染器用区块原点平移。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// 位置，相对区块原点，单位为方块。
    pub pos: [f32; 3],
    /// 贴图坐标，单位为方块：单格面为 0..1，合并面为 0..宽、0..高，渲染器应重复平铺。
    /// 带 [`FLAG_LIQUID_SURFACE`] 的面这里放流向：x、z 两个方向每秒流几格，静水为 0。
    pub uv: [f32; 2],
    /// 面的下标，同 [`Face::ALL`]，可由渲染器换算法线与明暗。
    pub face: u8,
    /// 逻辑纹理槽位。
    pub texture: u32,
    /// 环境遮蔽等级：0 无遮蔽，3 最暗。
    pub ao: u8,
    /// 天光，0..=255，已在面角四格间平滑。
    pub sky_light: u8,
    /// 方块光，0..=255，已平滑。
    pub block_light: u8,
    /// 方块光的色调，各通道 0..=255，最亮通道为 255；白色表示无色，渲染器用它给方块光着色。
    pub tint: [u8; 3],
    /// 标志位，见 `FLAG_*`。
    pub flags: u8,
}

/// 一个区块的网格。索引为三角形列表，逆时针为正面。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    /// 顶点表。
    pub vertices: Vec<Vertex>,
    /// 三角形索引，每三个一组。
    pub indices: Vec<u32>,
}

impl MeshData {
    /// 是否没有任何三角形。
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// 清空顶点与索引，保留已分配容量以供复用。
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }
}

/// 一个区块的两组网格：不透明先画，半透明关闭深度写入后由远到近画。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkMesh {
    /// 不透明部分，先画。
    pub opaque: MeshData,
    /// 半透明部分，后画。
    pub translucent: MeshData,
}

impl ChunkMesh {
    /// 清空两组网格数据，保留已分配容量以供复用。
    pub fn clear(&mut self) {
        self.opaque.clear();
        self.translucent.clear();
    }
}

/// 网格生成器接口，可换成合并面等实现而不影响调用方。
pub trait ChunkMesher {
    /// 生成 `chunk` 的网格，附加画法按 `detail`。邻接区块未加载时按空气处理，加载后应重建。
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh;

    /// 复用输出容器生成 `chunk` 的网格，保留容量以减少工作线程堆分配。
    fn mesh_detail_into(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
        out: &mut ChunkMesh,
    ) {
        *out = self.mesh_detail(world, registry, chunk, detail);
    }

    /// 不带附加画法的网格。
    fn mesh(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> ChunkMesh {
        self.mesh_detail(world, registry, chunk, MeshDetail::default())
    }

    /// 网格生成后的补充处理。调用方对任何细度的网格都调用一次，默认不改。
    fn decorate(&self, _chunk: ChunkPos, _mesh: &mut ChunkMesh) {}
}

/// 逐面剔除加环境遮蔽与平滑光照。只生成与透明方块或空气相邻的面，每格一个四边形。
#[derive(Clone, Copy, Debug, Default)]
pub struct FaceCullMesher;

impl ChunkMesher for FaceCullMesher {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        let mut out = ChunkMesh::default();
        self.mesh_detail_into(world, registry, chunk, detail, &mut out);
        out
    }

    fn mesh_detail_into(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
        out: &mut ChunkMesh,
    ) {
        out.clear();
        with_mesh_scratch(|scratch| {
            let sb = scratch.take_sampler();
            let s = Sampler::new_with(world, registry, chunk, sb, &mut scratch.tint_scratch)
                .with_detail(detail);
            let origin = chunk.origin();
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    for x in 0..CHUNK_SIZE {
                        let pos = origin.offset([x, y, z]);
                        let id = s.block(pos);
                        if !registry.is_visible(id)
                            || registry.is_partial(id)
                            || registry.fluid(id).is_some()
                        {
                            continue;
                        }
                        let translucent = registry.is_translucent(id);
                        for face in Face::ALL {
                            if let Some(info) = s.face_info_for(pos, id, face) {
                                let target = if translucent {
                                    &mut out.translucent
                                } else {
                                    &mut out.opaque
                                };
                                emit_quad(target, [x, y, z], face, &info, 1, 1);
                            }
                        }
                    }
                }
            }
            mesh_special(&s, chunk, out);
            if detail.bushy_leaves {
                mesh_bushy(&s, chunk, &mut out.opaque);
            }
            mesh_cover(&s, chunk, detail, &mut out.opaque);
            scratch.put_sampler(s.into_parts());
        });
    }
}
