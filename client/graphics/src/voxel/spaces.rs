//! 会动的方块格子：每个格子有自己的区块表和一份摆放，方块不动，只换摆放。
//!
//! 选区块时把相机和太阳换到格子坐标里，剔除、远近排序、按朝向取舍都和静止世界用同一套代码；
//! 着色器再按第 2 组的摆放把顶点和法线换回世界。远处且区块多的空间改为按空间合批绘制，
//! 近处保持逐区块路径不变。
//!
//! 目前的限制：半透明方块按格子整体从远到近画在静止世界的之后，水面后方的玻璃会叠错先后；
//! 不参与两遍剔除。
use super::chunk_table::{ChunkTable, Sheets};
use super::gpu_buf::{self, GrowBuffer};
use super::select::Selection;
use super::shadow_layer::Casters;
use super::{indirect_buffer, ORIGIN_BYTES};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mw_scene::voxel::{Bounds, Placement, RingBend, SpaceId};
use std::collections::BTreeMap;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

mod api;
mod batch;
mod batch_plan;
#[cfg(test)]
mod batch_tests;
mod shadow;

use batch::SpaceBatch;
use shadow::MovingShadows;
pub use shadow::ShadowPace;

/// 新格子的缓冲先按这么多个区块备，小载具不必占一大块。
const FIRST_CHUNKS: u64 = 16;

/// 外接球半径超过它的格子不当载具，格。
const LARGEST_CABIN: f32 = 64.;

/// 摆放在原点缓冲那一组里的绑定编号，着色器里写死同一个数。
pub(super) const PLACE_BINDING: u32 = 7;

/// [`PLACE_BINDING`] 的内容，布局与 `surface.wgsl`、`motion.wgsl` 的 `Space` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Place {
    now: [f32; 16],
    was: [f32; 16],
    /// 大环的半径、甲板半宽、几倍远才融进天色（1 或 [`RingBend::CLEAR`]），最后补零；不是环时全为零。
    ring: [f32; 4],
}

impl Place {
    fn new(now: &Placement, was: &Placement, ring: Option<RingBend>) -> Self {
        Self {
            now: now.matrix().to_cols_array(),
            was: was.matrix().to_cols_array(),
            ring: ring.map_or([0.; 4], |r| {
                [
                    r.radius,
                    r.deck_half,
                    if r.lofty { RingBend::CLEAR } else { 1. },
                    0.,
                ]
            }),
        }
    }
}

/// 一份摆放的缓冲，先按不动写好。
pub(super) fn place_buffer(device: &Device, queue: &Queue) -> Buffer {
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("space place"),
        size: std::mem::size_of::<Place>() as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let rest = Place::new(&Placement::REST, &Placement::REST, None);
    queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&rest));
    buffer
}

pub(super) struct Space {
    pub table: ChunkTable,
    light_slots: (u64, Vec<u32>),
    /// 不透明的面，倒影里找它用。
    pub faces: super::movers::Faces,
    /// 还没摆放过、或藏起来的格子不画。
    pub place: Option<Placement>,
    /// 弯成大环的格子才有。
    ring: Option<RingBend>,
    /// 上一帧画在哪；刚出现或刚断开时没有。
    was: Option<Placement>,
    /// 有网格的范围和它对应的槽位版本。
    bounds: (u64, Option<Bounds>),
    selection: Selection,
    /// 近处、远处两张阴影图各自的投射体。
    pub casters: [Casters; 2],
    origins: GrowBuffer,
    place_buffer: Buffer,
    /// 缓冲里现在写着的摆放。
    written: Option<[Placement; 2]>,
    pub group: BindGroup,
    /// 画水和补画玻璃用的两组，见 `water.rs`；原点缓冲或场景贴图换新后重建。
    pub water: Option<[BindGroup; 2]>,
    /// 画冰和玻璃用的两组，见 `clear.rs`，重建的时机同上。
    pub clear: Option<[BindGroup; 2]>,
    /// 不透明、半透明的间接参数。
    indirect: Option<[GrowBuffer; 2]>,
    /// 含半透明网格的区块数；为 0 且合批启用时跳过逐区块 `Selection`。
    translucent_chunks: usize,
    /// 远处或多区块空间的不透明合批状态。
    batch: SpaceBatch,
}

impl Space {
    fn new(
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        zero_origins: &Buffer,
        mdi: bool,
    ) -> Self {
        let usage = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let bytes = ORIGIN_BYTES * FIRST_CHUNKS;
        let origins = GrowBuffer::new(device, "space origins", bytes, usage);
        let place_buffer = place_buffer(device, queue);
        let args = |label| indirect_buffer(device, label, FIRST_CHUNKS);
        let batch = SpaceBatch::new(device, layout, zero_origins, &place_buffer, mdi);
        Self {
            table: ChunkTable::default(),
            light_slots: Default::default(),
            faces: Default::default(),
            place: None,
            ring: None,
            was: None,
            bounds: (0, None),
            selection: Selection::default(),
            casters: [(); 2].map(|()| Casters::new(mdi.then(|| args("space shadow indirect")))),
            group: gpu_buf::origin_bind_group(device, layout, origins.buffer(), &place_buffer),
            water: None,
            clear: None,
            origins,
            place_buffer,
            written: None,
            indirect: mdi
                .then(|| ["space opaque indirect", "space translucent indirect"].map(args)),
            translucent_chunks: 0,
            batch,
        }
    }

    /// 只在区块表变化时找有灯的槽位。大环的顶点经过弯曲，不能套刚体变换。
    pub fn light_chunks(
        &mut self,
    ) -> impl Iterator<Item = ([i64; 3], &[mw_scene::voxel::lamps::Lamp])> {
        let table = &self.table;
        let (version, slots) = &mut self.light_slots;
        if *version != table.version() {
            *version = table.version();
            slots.clear();
            slots.extend((0..table.len() as u32).filter(|&s| !table.chunk(s).lamps.is_empty()));
        }
        let bend = self.ring.is_some();
        slots
            .iter()
            .take(if bend { 0 } else { slots.len() })
            .map(|&s| {
                (
                    table.keys()[s as usize].map(i64::from),
                    table.chunk(s).lamps.as_slice(),
                )
            })
    }

    /// 换渲染原点：摆放的位置跟着挪。
    pub fn shift(&mut self, by: glam::DVec3) {
        for place in [&mut self.place, &mut self.was].into_iter().flatten() {
            place.at -= by;
        }
        self.written = None;
    }

    /// 有网格的范围，格子坐标。
    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds.1
    }

    /// 离世界里的一点多远；没摆放或没有区块时是 `None`。
    pub fn distance(&self, p: Vec3) -> Option<f32> {
        Some(self.bounds()?.distance(self.place?.point_in(p)))
    }

    /// 着色器取顶点要的两份缓冲：区块原点和摆放。
    pub fn buffers(&self) -> [&Buffer; 2] {
        [self.origins.buffer(), &self.place_buffer]
    }
}

/// 全部会动的格子。
pub(super) struct Spaces {
    pub all: BTreeMap<SpaceId, Space>,
    /// 静止世界用的摆放，恒为不动。
    pub rest: Buffer,
    /// 合批网格共用的全零原点缓冲（16 字节）。
    pub zero_origins: Buffer,
    /// 由远到近，半透明按这个顺序画。
    order: Vec<SpaceId>,
    pub shadows: MovingShadows,
}

impl Spaces {
    pub fn new(device: &Device, rest: Buffer) -> Self {
        let zero_origins = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("space zero origins"),
            contents: bytemuck::bytes_of(&[0.0f32; 4]),
            usage: BufferUsages::STORAGE,
        });
        Self {
            all: BTreeMap::new(),
            rest,
            zero_origins,
            order: Vec::new(),
            shadows: MovingShadows::default(),
        }
    }

    /// 离镜头最近的载具占的范围，它里面没有云：世界到以范围正中为原点的格子坐标，和半边长。
    /// 大环和整座会动的建筑太大，里面本来就该有云，不算。
    pub fn cabin(&self) -> Option<(Mat4, Vec3)> {
        let small = |s: &&Space| {
            s.ring.is_none() && s.bounds().is_some_and(|b| b.radius() <= LARGEST_CABIN)
        };
        let spaces = self.order.iter().rev().filter_map(|id| self.all.get(id));
        let space = spaces.filter(|s| s.place.is_some()).find(small)?;
        let (place, bounds) = (space.place?, space.bounds()?);
        let to_centre = Mat4::from_translation(-bounds.centre());
        let half = (bounds.max - bounds.min) * 0.5;
        Some((to_centre * place.matrix().inverse(), half))
    }

    /// 看得见的格子，由远到近。
    fn visible(&self) -> impl DoubleEndedIterator<Item = &Space> {
        let spaces = self.order.iter().filter_map(|id| self.all.get(id));
        spaces.filter(|s| s.is_visible())
    }

    /// 看得见的格子里有哪些半透明方块。
    pub fn sheets(&self) -> Sheets {
        self.visible()
            .filter(|s| s.translucent_chunks > 0)
            .fold(Sheets::default(), |seen, s| {
                seen.or(s.selection.sheets(&s.table))
            })
    }

    /// 看得见的区块数和绘制调用数。
    pub fn counts(&self) -> [usize; 2] {
        self.visible().fold([0; 2], |[chunks, calls], s| {
            let mdi = s.indirect.is_some();
            let (drawn, opaque_calls) = if s.batch.is_active() {
                let d = if s.batch.is_visible() {
                    s.table.len()
                } else {
                    0
                };
                (d, s.batch.draw_calls(mdi))
            } else {
                (s.selection.len(), s.selection.opaque.draw_calls(mdi))
            };
            let clear_calls = if s.translucent_chunks > 0 {
                s.selection.translucent.draw_calls(mdi)
            } else {
                0
            };
            [chunks + drawn, calls + opaque_calls + clear_calls]
        })
    }

    /// 这一帧画完了：现在的摆放就是下一帧的“上一帧”。
    pub fn finish_frame(&mut self) {
        for space in self.all.values_mut() {
            space.was = space.place;
        }
    }
}
