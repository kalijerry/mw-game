//! CPU 端保留已排入队列的精确字节，区块更新只写变化包围区间。
use super::slots::{record, SlotUploads, EMPTY};
use super::{
    bricks, reflection_bricks, shape, summary, GridRange, Material, ShapeBox, VoxelGrid, CELLS,
    SHAPED,
};
use std::ops::Range;
use wgpu::{Buffer, Queue};

static ZERO_CELLS: [u32; CELLS] = [0; CELLS];

/// 一批体素数据实际交给队列写入的字节和调用次数，不含每帧的射线参数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UploadStats {
    /// 区块、细砖掩码、槽位记录和材质表写入的总字节数。
    pub bytes: u64,
    /// 对这些缓冲调用 `write_buffer` 的次数。
    pub writes: u64,
}

impl UploadStats {
    pub(super) fn write<T: bytemuck::NoUninit>(
        &mut self,
        queue: &Queue,
        buffer: &Buffer,
        first: usize,
        values: &[T],
    ) {
        let bytes = bytemuck::cast_slice(values);
        queue.write_buffer(buffer, (first * size_of::<T>()) as u64, bytes);
        self.bytes += bytes.len() as u64;
        self.writes += 1;
    }
}

#[derive(Default)]
struct CellShadow {
    // 从未写过非零字的槽位由全零缓冲隐式表示。槽位改了归属也保留它的物理内容。
    words: Option<Box<[u32; CELLS]>>,
    lights_current: bool,
}

impl CellShadow {
    /// 所有位都写入。返回材质编号是否变化，只有它参与占用摘要和发光格查找。
    fn write(
        &mut self,
        at: usize,
        next: &[u32; CELLS],
        send: impl FnOnce(usize, &[u32], &[u32], bool),
    ) -> bool {
        let before = self.words.as_deref().unwrap_or(&ZERO_CELLS);
        let Some(diff) = changed_span(before, next) else {
            return false;
        };
        let old = &before[diff.clone()];
        let new = &next[diff.clone()];
        let material_changed = cell_bits_changed(old, new, 0xffff);
        send(at * CELLS + diff.start, old, new, material_changed);
        match &mut self.words {
            Some(words) => words[diff.clone()].copy_from_slice(&next[diff]),
            None => self.words = Some(Box::new(*next)),
        }
        material_changed
    }
}

fn cell_bits_changed(old: &[u32], new: &[u32], mask: u32) -> bool {
    old.iter().zip(new).any(|(a, b)| (a ^ b) & mask != 0)
}

pub(super) struct Uploads {
    cells: Vec<CellShadow>,
    pub(super) slots: SlotUploads,
    packed: Vec<[u32; 4]>,
    packed_next: Vec<[u32; 4]>,
    shape_places: Vec<u32>,
    pub(super) stats: UploadStats,
    pub(super) batched: bool,
}

impl Uploads {
    pub(super) fn new(range: GridRange) -> Self {
        Self {
            cells: (0..range.near()).map(|_| CellShadow::default()).collect(),
            slots: SlotUploads::new(range.count()),
            packed: Vec::new(),
            packed_next: Vec::new(),
            shape_places: Vec::new(),
            stats: UploadStats::default(),
            batched: false,
        }
    }
}

/// 快速略过相同的小片，再在首尾有变化的小片中精确定位。
/// 两处变化离得远时重传中间的原值，一个区块的格数据仍至多写一次。
pub(super) fn changed_span<T: PartialEq>(before: &[T], next: &[T]) -> Option<Range<usize>> {
    const GROUP: usize = 64;
    debug_assert_eq!(before.len(), next.len());
    let mut pairs = before.chunks(GROUP).zip(next.chunks(GROUP));
    let first_group = pairs.clone().position(|(a, b)| a != b)?;
    let last = pairs.rposition(|(a, b)| a != b).expect("已有不同的一组");
    let first = first_group * GROUP;
    let start = first
        + before[first..]
            .iter()
            .zip(&next[first..])
            .position(|(a, b)| a != b)?;
    let last = last * GROUP;
    let end = last
        + before[last..]
            .iter()
            .zip(&next[last..])
            .rposition(|(a, b)| a != b)?
        + 1;
    Some(start..end)
}

impl VoxelGrid {
    pub(super) fn upload_materials(
        &mut self,
        queue: &Queue,
        materials: &[Material],
        shapes: &[Vec<ShapeBox>],
    ) {
        let uploads = &mut self.uploads;
        shape::pack(
            materials,
            shapes,
            &mut uploads.packed_next,
            &mut uploads.shape_places,
        );
        let len = uploads.packed_next.len();
        let end = len.max(uploads.packed.len());
        // 扩张的旧值和缩短的新尾部都为零，旧盒子不会留在缓冲里。
        uploads.packed.resize(end, [0; 4]);
        uploads.packed_next.resize(end, [0; 4]);
        let next = uploads.packed_next.as_flattened();
        if let Some(diff) = changed_span(uploads.packed.as_flattened(), next) {
            self.lighting_revision = self.lighting_revision.wrapping_add(1);
            uploads
                .stats
                .write(queue, &self.materials, diff.start, &next[diff]);
        }
        if let Some(bricks) = self
            .bricks
            .as_mut()
            .filter(|_| bricks::emission_changed(&self.table, materials))
        {
            // 卸载时仍保留物理槽位，之后相同的格数据可以直接复用。
            for (at, shadow) in uploads.cells.iter().enumerate() {
                if let Some(cells) = &shadow.words {
                    bricks.update(at, cells, materials, |first, words| {
                        uploads.stats.write(queue, &self.cells, first, words);
                    });
                }
            }
        }
        uploads.packed_next.truncate(len);
        std::mem::swap(&mut uploads.packed, &mut uploads.packed_next);
        for cells in &mut uploads.cells {
            cells.lights_current = false;
        }
    }

    pub(super) fn update_cells(
        &mut self,
        queue: &Queue,
        at: usize,
        chunk: [i32; 3],
        cells: &[u32; CELLS],
    ) {
        let shadow = &mut self.uploads.cells[at];
        let stats = &mut self.uploads.stats;
        let buffer = &self.cells;
        let previous = self.uploads.slots.get(at);
        let already_loaded = self.held[at] == Some(chunk) && previous[6] == 0;
        let mut ray_changed = !already_loaded;
        let material_changed = shadow.write(at, cells, |first, old, new, material_changed| {
            stats.write(queue, buffer, first, new);
            if let Some(bricks) = self
                .bricks
                .as_mut()
                .filter(|_| material_changed || cell_bits_changed(old, new, SHAPED))
            {
                bricks.update(at, cells, &self.table, |first, words| {
                    stats.write(queue, buffer, first, words);
                });
            }
            if let Some(bricks) = self
                .reflection_bricks
                .as_mut()
                .filter(|_| reflection_bricks::occupancy_changed(old, new))
            {
                bricks.update(at, cells, |first, words| {
                    stats.write(queue, buffer, first, words);
                });
            }
            // 仅实际改写已驻留格子时清除间接光历史。光级变化也算，不要求遮挡改变。
            if already_loaded {
                self.lighting_revision = self.lighting_revision.wrapping_add(1);
            }
            if self.ray_lamps.is_some() && !ray_changed {
                ray_changed = crate::ray_lamps::occlusion_changed(old, new);
            }
        });
        if let Some(rays) = self.ray_lamps.as_mut().filter(|_| ray_changed) {
            rays.replace(self.held[at], chunk, cells);
        }
        if material_changed || !already_loaded {
            let (filled, mask) = summary(cells);
            self.uploads
                .slots
                .update(at, record(chunk, filled, mask, false));
        } else {
            let mut loaded = previous;
            loaded[7] = i32::from(chunk[0] != i32::MAX);
            self.uploads.slots.update(at, loaded);
        }
        if material_changed || !already_loaded || !shadow.lights_current {
            if let Some(old) = self.held[at].replace(chunk) {
                self.lights.remove(old);
            }
            self.lights.set(chunk, cells, &self.table);
            shadow.lights_current = true;
        }
    }

    pub(super) fn mark_expected(&mut self, at: usize, chunk: [i32; 3]) {
        if self.held[at] == Some(chunk) {
            // 常规追踪仍可沿用旧内容，分段光束只认本次更新完成的槽位。
            let mut pending = self.uploads.slots.get(at);
            pending[7] = 0;
            self.uploads.slots.update(at, pending);
            return;
        }
        self.uploads.slots.update(at, record(chunk, 0, 0, true));
        if let Some(old) = self.held[at].replace(chunk) {
            self.lights.remove(old);
        }
    }

    pub(super) fn clear_slot(&mut self, at: usize) {
        self.uploads.slots.update(at, EMPTY);
    }

    pub(super) fn flush_slots_if_unbatched(&mut self, queue: &Queue) {
        if !self.uploads.batched {
            self.flush_slots(queue);
        }
    }

    pub(super) fn flush_slots(&mut self, queue: &Queue) {
        let uploads = &mut self.uploads;
        uploads.slots.flush(|first, records| {
            uploads.stats.write(queue, &self.slots, first, records);
        });
    }
}

#[cfg(test)]
mod tests;
