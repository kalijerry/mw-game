//! 显卡上的体素网格：相机周围方块的材质和占用，供着色器做射线步进。
//!
//! 默认不创建，谁要用谁建，建了才占显存。布局与更新方式见
//! `docs/design/foundation/voxel-grid.md`。
use crate::lights::LightList;
use wgpu::*;

mod access;
mod bricks;
mod lod;
mod part;
mod reflection_bricks;
mod shape;
mod slots;
mod tracing;
mod upload;

pub use access::GridWriter;
pub(crate) use bricks::sparse_bricks_enabled;
pub use lod::GridRange;
/// 反射、遮挡和间接光共用的网格寻址与粗砖解码。
pub const LOD_SOURCE: &str = include_str!("voxel/shaders/top/voxel_lod.wgsl");
pub use part::{LampLook, LampPart, LAMP_PARTS};
pub(crate) use reflection_bricks::reflection_bricks_enabled;
pub use shape::{ShapeBox, SHAPE_BOXES};
pub use tracing::Tracing;
pub use upload::UploadStats;

/// 关闭远距时每个方向能放下的区块数（x、y、z）。
pub const SPAN: [i32; 3] = [16, 8, 16];
/// 关闭远距时的区块槽位总数。
pub const SLOTS: u64 = (SPAN[0] * SPAN[1] * SPAN[2]) as u64;
/// 一个区块的格数。
pub const CELLS: usize = 16 * 16 * 16;

const CELL_BYTES: u64 = (CELLS * 4) as u64;
const SLOT_BYTES: u64 = 32;
const MATERIAL_BYTES: u64 = 16;
/// 倒影射线的方向每这么多帧重来一遍。
const TURNS: u32 = 64;
/// 材质表的项数。0 号留给空气。
pub const MATERIALS: usize = 1 << 16;

/// 一种材质在网格里要用到的属性。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Material {
    /// 反射颜色（显示编码）。
    pub albedo: [u8; 3],
    /// 发光强度，0 到 15。
    pub emission: u8,
    /// 有几成是金属，0 到 15。倒影里照到金属时按它映着四周算，不当成刷了漆的。
    pub metal: u8,
    /// 六个面的贴图，顺序是 +X、−X、+Y、−Y、+Z、−Z。
    pub tiles: [u16; 6],
    /// 标了 [`LAMP_ONLY`] 的灯在倒影里的样子。填了就不存贴图。
    pub lamp: Option<LampLook>,
    /// 标了 [`SHAPED`] 的方块用哪一份形状，是 [`VoxelGrid::set_materials`] 里 `shapes` 的下标。填了就不存贴图。
    pub shape: Option<u16>,
}

impl Material {
    /// 显卡上的一项：第一个字是颜色，最高字节低四位发光、高四位金属，后三个字每个放一对面的贴图，正面在低位；
    /// 不是整格的灯改放 [`LampLook`]。
    fn packed(self) -> [u32; 4] {
        let [r, g, b] = self.albedo;
        let pair = |i: usize| u32::from(self.tiles[i]) | u32::from(self.tiles[i + 1]) << 16;
        let first = u32::from_le_bytes([r, g, b, self.emission.min(15) | self.metal.min(15) << 4]);
        if let Some(lamp) = self.lamp {
            let [a, b, c] = lamp.packed();
            return [first, a, b, c];
        }
        [first, pair(0), pair(2), pair(4)]
    }
}

/// 一格的编码：0–15 位材质编号（0 是空气），16–19 位天光，20–23 位方块光，
/// 24 位 [`LEAFY`]，25 位 [`LAMP_ONLY`]，两位都有是 [`SHAPED`]，26–31 位是它连着哪几个方向；
/// 材质编号为 0 时 26、27 位是 [`WATER`] 和 [`SPRIG`]。
pub fn cell(material: u16, sky: u8, block: u8) -> u32 {
    u32::from(material) | u32::from(sky.min(15)) << 16 | u32::from(block.min(15)) << 20
}

/// 贴图有洞的整格方块（树叶）：倒影按贴图穿过去，间接光当空气。
pub const LEAFY: u32 = 1 << 24;
/// 不是整格的发光方块（火把）：倒影里只画 [`Material::lamp`] 那几个盒子，标了就要填。
pub const LAMP_ONLY: u32 = 1 << 25;

/// 盒子拼成的方块（台阶、栅栏、管道）：只有 [`Material::shape`] 那几个盒子挡射线，标了就要填。
pub const SHAPED: u32 = LEAFY | LAMP_ONLY;

/// 这一格是水。材质编号仍是 0，射线照样穿过去，只有水面要知道光在水里走了多远。
/// 和 [`links`] 共用高位，那边的格子材质编号不为 0。
pub const WATER: u32 = 1 << 26;
/// 这一格是花草。长在水里的占着一整格，不能当成水到这里为止。
pub const SPRIG: u32 = 1 << 27;

/// [`SHAPED`] 的格子连着哪几个方向，第 `i` 位是第 `i` 个面。
pub fn links(mask: u8) -> u32 {
    u32::from(mask & 63) << 26
}

/// 这一格有没有东西。只看材质编号，光照位不算。
pub fn occupied(cell: u32) -> bool {
    cell & 0xffff != 0
}

/// 区块里的占用格数，和每个 4×4×4 小块有没有东西（下标 `x + z*4 + y*16`）。
pub fn summary(cells: &[u32; CELLS]) -> (i32, u64) {
    let mut filled = 0;
    let mut mask = 0u64;
    for (i, _) in cells.iter().enumerate().filter(|(_, &c)| occupied(c)) {
        let (x, z, y) = (i % 16, i / 16 % 16, i / 256);
        filled += 1;
        mask |= 1 << (x / 4 + z / 4 * 4 + y / 4 * 16);
    }
    (filled, mask)
}

/// 区块坐标落在哪个槽位。相距整数个 [`SPAN`] 的区块共用槽位。
pub fn slot(chunk: [i32; 3]) -> u32 {
    let [x, y, z] = [0, 1, 2].map(|i| chunk[i].rem_euclid(SPAN[i]));
    (x + z * SPAN[0] + y * SPAN[0] * SPAN[2]) as u32
}

/// 网格的三个缓冲和每个槽位当前装的是谁。
pub struct VoxelGrid {
    cells: Buffer,
    range: GridRange,
    coarse: Option<lod::Coarse>,
    bricks: Option<bricks::BrickMasks>,
    reflection_bricks: Option<reflection_bricks::ReflectionBricks>,
    slots: Buffer,
    materials: Buffer,
    held: Vec<Option<[i32; 3]>>,
    pub(crate) ray_lamps: Option<crate::ray_lamps::Scene>,
    /// 材质表在内存里的一份，找发光格用。
    table: Vec<Material>,
    uploads: upload::Uploads,
    lights: LightList,
    serial: u64,
    revision: u64,
    lighting_revision: u64,
    /// 倒影步进的参数，着色器读。
    tracing: Buffer,
    // 与新缓冲的全零内容一致。按位比较保留浮点数的精确表示。
    tracing_words: [u32; 8],
    pub(crate) stable_reflection: bool,
    /// 倒影射线轮到第几组方向，从 1 数到 [`TURNS`]。
    turn: u32,
}

impl VoxelGrid {
    /// 分配空网格。
    pub fn new(device: &Device) -> Self {
        Self::numbered(device, 0, GridRange::STANDARD)
    }

    fn numbered(device: &Device, serial: u64, range: GridRange) -> Self {
        let buffer = |label, size| {
            // 新缓冲是全零：所有槽位的占用格数为 0，整个网格是空的。
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let bricks = bricks::BrickMasks::for_device(device, range.near());
        let reflection_bricks =
            reflection_bricks::ReflectionBricks::for_device(device, range.near());
        let cells_size = range.bytes(bricks.is_some(), reflection_bricks.is_some());
        Self {
            range,
            coarse: lod::Coarse::new(range, cells_size),
            cells: buffer("voxel grid cells", cells_size),
            bricks,
            reflection_bricks,
            slots: buffer("voxel grid slots", range.count() as u64 * SLOT_BYTES),
            materials: buffer("voxel grid materials", MATERIALS as u64 * MATERIAL_BYTES),
            held: vec![None; range.near()],
            // 粗砖可以填补近景空槽，沿粗砖可见性时由原步进负责。
            ray_lamps: (range.outer == 0 && crate::ray_lamps::enabled(device))
                .then(Default::default),
            table: Vec::new(),
            uploads: upload::Uploads::new(range),
            lights: LightList::default(),
            turn: 0,
            tracing_words: [0; 8],
            stable_reflection: false,
            serial,
            revision: 0,
            lighting_revision: 0,
            tracing: device.create_buffer(&BufferDescriptor {
                label: Some("reflection tracing"),
                size: Tracing::BYTES,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// `array<u32>`，近景每槽位 4096 格，格内下标 `x + z*16 + y*256`。
    /// 启用稀疏砖块时，占用掩码接在近景格数据之后，远距数据在缓冲末尾。
    pub fn cells(&self) -> &Buffer {
        &self.cells
    }

    /// 每槽位一项：`vec4<i32>`（区块坐标和占用格数）加 `vec4<u32>`（前两个是小块掩码，
    /// 第三个为 1 表示内容还没写进来，第四个低位为 1 表示就绪，仍须核对区块坐标）。
    /// 远距槽占用数为负时，绝对值是粗砖首字下标。第四个字的 16–23 位为光照。
    pub fn slots(&self) -> &Buffer {
        &self.slots
    }

    /// `array<vec4<u32>>`，按材质编号排列：颜色和发光，然后是三对面的贴图。
    pub fn materials(&self) -> &Buffer {
        &self.materials
    }

    /// 倒影步进的参数，布局见 [`Tracing::packed`]。
    pub(crate) fn tracing(&self) -> &Buffer {
        &self.tracing
    }

    /// 每画一帧调用一次。`history` 为真时后面有时域累积，射线逐帧换方向。
    pub(crate) fn write_tracing(&mut self, queue: &Queue, tracing: Tracing, history: bool) {
        self.turn = self.turn % TURNS + 1;
        let packed = tracing.packed(history.then_some(self.turn), self.stable_reflection);
        let next = packed.map(f32::to_bits);
        let mut words = self.tracing_words.iter().zip(&next);
        if let Some(first) = words.clone().position(|(old, new)| old != new) {
            let last = words.rposition(|(old, new)| old != new).unwrap_or(first);
            let offset = (first * size_of::<u32>()) as u64;
            queue.write_buffer(
                &self.tracing,
                offset,
                bytemuck::cast_slice(&next[first..=last]),
            );
            self.tracing_words = next;
        }
    }

    /// 网格里现有的灯。
    pub fn lights(&self) -> &LightList {
        &self.lights
    }

    /// 换掉整张材质表：第 `i` 项对应编号 `i`。超出 [`MATERIALS`] 的部分不要，盒子也算在里面。
    pub fn set_materials(
        &mut self,
        queue: &Queue,
        materials: Vec<Material>,
        shapes: &[Vec<ShapeBox>],
    ) {
        self.upload_materials(queue, &materials, shapes);
        self.table = materials;
    }

    /// 写入一个区块，顶掉槽位里原来的。
    pub fn set(&mut self, queue: &Queue, chunk: [i32; 3], cells: &[u32; CELLS]) {
        let at = self.range.index(chunk);
        self.update_cells(queue, at, chunk, cells);
        self.flush_slots_if_unbatched(queue);
    }

    /// 区块已经加载，内容还没轮到写。射线穿过它时不能说看见了天空。
    /// 已经写过内容的区块保持原样，等新内容来换。
    pub fn expect(&mut self, queue: &Queue, chunk: [i32; 3]) {
        let at = self.range.index(chunk);
        if let Some((rays, old)) = self.ray_lamps.as_mut().zip(self.held[at]) {
            if old != chunk {
                rays.remove(old);
            }
        }
        self.mark_expected(at, chunk);
        self.flush_slots_if_unbatched(queue);
    }

    /// 区块卸载。槽位已被别的区块顶掉时什么也不做。
    pub fn remove(&mut self, queue: &Queue, chunk: [i32; 3]) {
        let at = self.range.index(chunk);
        if self.held[at] == Some(chunk) {
            if let Some(rays) = &mut self.ray_lamps {
                rays.remove(chunk);
            }
            self.lighting_revision = self.lighting_revision.wrapping_add(1);
            self.clear_slot(at);
            self.held[at] = None;
            self.lights.remove(chunk);
            self.flush_slots_if_unbatched(queue);
        }
    }
}

#[cfg(test)]
mod tests;
