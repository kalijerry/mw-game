//! 合批的生物：每种造型常驻显存，每帧每只只传位置、朝向、受光和关节量，同一种一次画完。
//! 关节在顶点着色器里转，见 `shaders/creature_pose.wgsl`。实例放在逐实例顶点缓冲里，不占绑定组。
mod lamp;
mod stock;
mod upload;

use super::dynamic::{RingIndex, RING_SLOTS};
use super::gpu_buf::GrowBuffer;
use super::movers::{Which, MOST, REACH};
use super::VoxelRenderer;
use mw_scene::voxel::creature::herd::{
    CreatureFrame, CreatureInstance, CreatureRun, Herd, MirrorReach, CREATURE_BYTES,
};
use mw_scene::voxel::creature::JOINT_BYTES;
#[cfg(test)]
use std::collections::HashMap;
use stock::Stock;
use wgpu::*;

const JOINT: [VertexAttribute; 2] = vertex_attr_array![9 => Float32x3, 10 => Sint8x4];
const NOW: [VertexAttribute; 6] = vertex_attr_array![
    3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x3, 8 => Uint8x4
];
const WAS: [VertexAttribute; 5] = vertex_attr_array![
    11 => Float32x4, 12 => Float32x4, 13 => Float32x4, 14 => Float32x4, 15 => Float32x3
];

/// 每个顶点跟着哪些关节量走，绑在第 1 路。
pub(crate) const JOINTS: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: JOINT_BYTES as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &JOINT,
};
/// 逐实例的姿势，绑在第 2 路。
pub(crate) const CREATURES: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: CREATURE_BYTES as u64,
    step_mode: VertexStepMode::Instance,
    attributes: &NOW,
};
/// 同一只上一帧的姿势，绑在第 3 路，只有运动通道用。
pub(crate) const CREATURES_WAS: VertexBufferLayout<'static> = VertexBufferLayout {
    attributes: &WAS,
    ..CREATURES
};

/// 一帧的姿势和同一批生物上一帧的姿势，先后相同。
struct Slot {
    now: GrowBuffer,
    was: GrowBuffer,
}

pub(crate) struct Creatures {
    stock: Option<Stock>,
    slots: [Slot; RING_SLOTS],
    ring: RingIndex,
    runs: Vec<CreatureRun>,
    /// 最近一次交来的，和再往前画过的那一帧的。位置是世界坐标，换渲染原点不影响。
    now: Vec<CreatureInstance>,
    was: Vec<CreatureInstance>,
    /// 交来以后还没有画过。
    fresh: bool,
    /// 复用上传字节缓冲与上一帧编号索引，避免每帧重新分配。
    now_bytes: Vec<u8>,
    was_bytes: Vec<u8>,
    places: upload::IdMap,
    /// 最近上传 `now` 对应的渲染原点，以及上一帧仍留在显存里的槽位。
    now_origin: Option<[i64; 2]>,
    prev_now_slot: Option<(usize, [i64; 2])>,
    /// 本帧运动通道直接复用的上一帧 `now` 槽位。
    use_prev_now: Option<usize>,
}

impl Creatures {
    pub fn new(device: &Device) -> Self {
        let usage = BufferUsages::VERTEX | BufferUsages::COPY_DST;
        let buffer = |label| GrowBuffer::new(device, label, 64 * CREATURE_BYTES as u64, usage);
        Self {
            stock: None,
            slots: std::array::from_fn(|_| Slot {
                now: buffer("creature poses"),
                was: buffer("creature poses before"),
            }),
            ring: RingIndex::default(),
            runs: Vec::new(),
            now: Vec::new(),
            was: Vec::new(),
            fresh: false,
            now_bytes: Vec::new(),
            was_bytes: Vec::new(),
            places: upload::IdMap::default(),
            now_origin: None,
            prev_now_slot: None,
            use_prev_now: None,
        }
    }

    pub fn has_draw(&self) -> bool {
        !self.runs.is_empty()
    }

    /// 本帧的绘制次数。
    pub fn draws(&self) -> usize {
        self.runs.len()
    }

    /// 这一帧不画了。
    pub fn clear(&mut self) {
        self.runs.clear();
        self.prev_now_slot = None;
        self.use_prev_now = None;
    }

    pub fn finish_frame(&mut self) {
        if !self.has_draw() {
            self.now.clear();
            self.now_origin = None;
            self.prev_now_slot = None;
            self.use_prev_now = None;
        }
        self.fresh = false;
    }

    fn take(&mut self, frame: &CreatureFrame) {
        // 连着交两次而中间没画时，“上一帧”仍是画过的那一次。
        if !self.fresh {
            std::mem::swap(&mut self.now, &mut self.was);
            self.prev_now_slot = self.now_origin.map(|o| (self.ring.current(), o));
        }
        self.fresh = true;
        self.now.clone_from(&frame.instances);
        self.runs.clone_from(&frame.runs);
    }

    /// 管线和绑定组由调用方设好。
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        let Some(stock) = self.stock.as_ref().filter(|_| self.has_draw()) else {
            return;
        };
        pass.set_vertex_buffer(0, stock.vertices.slice(..));
        pass.set_vertex_buffer(1, stock.joints.slice(..));
        let slot = &self.slots[self.ring.current()];
        pass.set_vertex_buffer(2, slot.now.buffer().slice(..));
        pass.set_index_buffer(stock.indices.slice(..), IndexFormat::Uint32);
        for run in &self.runs {
            if let Some(s) = stock.spans.get(run.shape as usize) {
                let who = run.first..run.first + run.count;
                pass.draw_indexed(s.first..s.first + s.count, s.base, who);
            }
        }
    }
}

/// 供单元测试核对上一帧编号匹配逻辑。
#[cfg(test)]
fn before<'a>(
    now: &'a [CreatureInstance],
    was: &'a [CreatureInstance],
) -> impl Iterator<Item = &'a CreatureInstance> {
    let mut places = None;
    now.iter().enumerate().map(move |(i, one)| {
        if let Some(same) = was.get(i).filter(|w| w.id == one.id) {
            return same;
        }
        let places =
            places.get_or_insert_with(|| was.iter().map(|w| (w.id, w)).collect::<HashMap<_, _>>());
        places.get(&one.id).copied().unwrap_or(one)
    })
}

impl crate::Renderer {
    /// 拼生物网格前按当前档位和显式追踪设置查询。平面倒影直接画实例，不用近处网格。
    pub fn creature_mirror_reach(&self, eye: [f64; 3]) -> Option<MirrorReach> {
        if !self.tracing().reflects() {
            return None;
        }
        self.voxel.as_ref()?.mirror_reach(eye)
    }
}

impl VoxelRenderer {
    /// 能不能合批画生物。资源包自带的着色器不会，那时生物要当动态模型交上来。
    pub fn draws_creatures(&self) -> bool {
        self.pipelines.creatures.is_some()
    }

    /// 分层管线支持的倒影范围。按本帧实际需求填 [`CreatureFrame::near`] 用
    /// [`crate::Renderer::creature_mirror_reach`]。
    pub fn mirror_reach(&self, eye: [f64; 3]) -> Option<MirrorReach> {
        self.layered().then_some(MirrorReach {
            eye,
            reach: REACH,
            faces: MOST,
        })
    }

    /// 一只都不画，反光面里的也撤掉。离开世界时用。
    pub fn clear_creatures(&mut self) {
        self.creatures.clear();
        self.reflect(Which::Creatures, &[]);
    }

    /// 合批画着的生物有几只。
    pub fn creature_count(&self) -> usize {
        let runs = self.creatures.runs.iter();
        runs.map(|r| r.count as usize).sum()
    }

    /// 换掉这一帧合批的生物。`herd` 多了造型时连同造型一起重传。
    pub fn set_creatures(&mut self, device: &Device, herd: &Herd, frame: &CreatureFrame) {
        let near = self.near_origin(&frame.near);
        self.reflect(Which::Creatures, &near);
        let creatures = &mut self.creatures;
        creatures.take(frame);
        if frame.instances.is_empty() {
            creatures.use_prev_now = None;
            creatures.now_origin = None;
            return;
        }
        let stale = |s: &Stock| s.revision != herd.revision();
        if creatures.stock.as_ref().is_none_or(stale) {
            let shapes = (herd.revision(), herd.shapes());
            creatures.stock = Some(Stock::new(device, &self.queue, &self.layers, shapes));
        }
        let origin = self.origin.blocks();
        let cur = creatures.ring.advance();
        if creatures.prev_now_slot.is_some_and(|(prev, _)| prev == cur) {
            creatures.prev_now_slot = None;
        }
        upload::write_now(&creatures.now, origin, &mut creatures.now_bytes);
        let slot_now = &mut creatures.slots[cur].now;
        slot_now.write_bytes(device, &self.queue, &creatures.now_bytes);
        let reuse = if creatures.was.is_empty() {
            // 首帧或此前未绘制过时，“上一帧”与本帧相同，直接复用本槽位 now 缓冲，避免重复打包上传。
            Some(cur)
        } else {
            creatures
                .prev_now_slot
                .filter(|&(prev, prev_origin)| prev != cur && prev_origin == origin)
                .filter(|_| upload::same_order(&creatures.now, &creatures.was))
                .map(|(prev, _)| prev)
        };
        creatures.use_prev_now = reuse;
        creatures.now_origin = Some(origin);
        if reuse.is_none() {
            upload::write_was(
                &creatures.now,
                &creatures.was,
                origin,
                &mut creatures.places,
                &mut creatures.was_bytes,
            );
            creatures.slots[cur]
                .was
                .write_bytes(device, &self.queue, &creatures.was_bytes);
        }
    }

    /// 写到与不透明区块相同的目标上。
    pub(super) fn draw_creatures(&self, pass: &mut RenderPass<'_>) {
        let pipeline = self.active().creatures.as_ref();
        if let Some(pipeline) = pipeline.filter(|_| self.creatures.has_draw()) {
            self.bind_solid(pass, pipeline);
            self.creatures.draw(pass);
        }
    }

    /// 运动通道：本帧与上一帧的姿势各绑一路。没有新姿势的那一帧谁都没动，不用画。
    pub(crate) fn draw_moved_creatures(&self, pass: &mut RenderPass<'_>) {
        if self.creatures.fresh {
            let was_buf = match self.creatures.use_prev_now {
                Some(prev) => self.creatures.slots[prev].now.buffer(),
                None => self.creatures.slots[self.creatures.ring.current()]
                    .was
                    .buffer(),
            };
            pass.set_vertex_buffer(3, was_buf.slice(..));
            self.creatures.draw(pass);
        }
    }
}

#[cfg(test)]
mod tests;
