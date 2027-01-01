//! 渲染器持有的那一份网格：要用时才建，装配入口经 [`GridWriter`] 写入。
use super::{GridRange, Material, ShapeBox, Tracing, UploadStats, VoxelGrid, CELLS};
use crate::caps::Item;
use crate::origin::Origin;
use crate::voxel::VoxelRenderer;
use crate::Renderer;
use mw_scene::Coord;
use std::sync::atomic::{AtomicU64, Ordering};
use wgpu::Queue;

static NEXT_SERIAL: AtomicU64 = AtomicU64::new(1);

/// 往网格里写材质和区块。
pub struct GridWriter<'a> {
    grid: &'a mut VoxelGrid,
    queue: &'a Queue,
    voxels: Option<&'a VoxelRenderer>,
    origin: Origin,
}

struct Batch<'writer, 'grid>(&'writer mut GridWriter<'grid>);

impl Drop for Batch<'_, '_> {
    fn drop(&mut self) {
        mw_trace::zone!("grid.upload.slots");
        self.0.grid.flush_slots(self.0.queue);
        self.0.grid.uploads.batched = false;
    }
}

impl GridWriter<'_> {
    /// 网格的编号。换过一次就不同，旧网格里的内容要重新写。
    pub fn serial(&self) -> u64 {
        self.grid.serial
    }

    /// 实际可用的近、远窗口。改变窗口会换网格编号。
    pub fn range(&self) -> GridRange {
        self.grid.range
    }

    /// 合并闭包内相邻的槽位写入，返回这一批的实际上传量。
    /// 闭包结束时先写槽位记录，随后渲染器才能提交依赖它们的命令。
    pub fn batch<R>(&mut self, update: impl FnOnce(&mut Self) -> R) -> (R, UploadStats) {
        assert!(!self.grid.uploads.batched, "体素网格的写入批次不能嵌套");
        self.grid.uploads.stats = UploadStats::default();
        self.grid.uploads.batched = true;
        let result = {
            let scope = Batch(self);
            update(scope.0)
        };
        (result, std::mem::take(&mut self.grid.uploads.stats))
    }

    /// 换掉整张材质表：第 `i` 项对应格里的编号 `i`，贴图用区块网格那套槽位号。
    /// 要先于用到它的区块写入。
    pub fn set_materials(&mut self, materials: Vec<Material>) {
        self.set_shaped_materials(materials, Vec::new());
    }

    /// 同上，另给盒子拼成的方块用的形状，[`Material::shape`] 是 `shapes` 的下标。
    pub fn set_shaped_materials(
        &mut self,
        mut materials: Vec<Material>,
        mut shapes: Vec<Vec<ShapeBox>>,
    ) {
        if let Some(v) = self.voxels {
            let whole = materials.iter_mut().flat_map(|m| &mut m.tiles);
            let boxes = shapes.iter_mut().flatten().flat_map(|b| &mut b.tiles);
            for tile in whole.chain(boxes) {
                *tile = v.tile_layer(*tile);
            }
        }
        self.grid.set_materials(self.queue, materials, &shapes);
        self.grid.mark_reflection_changed();
    }

    /// 区块加载或改动。格编码见 [`super::cell`]。
    pub fn set(&mut self, chunk: [Coord; 3], cells: &[u32; CELLS]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.set_coarse(self.queue, local, cells);
            self.grid.set(self.queue, local, cells);
            self.grid.mark_reflection_changed();
        }
    }

    /// 区块已经加载、排着队等写入。写入前射线把它当作看不清，而不是露天。
    pub fn expect(&mut self, chunk: [Coord; 3]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.expect_coarse(local);
            self.grid.expect(self.queue, local);
            self.grid.mark_reflection_changed();
        }
    }

    /// 远景区块只写粗砖，不挤占近景槽位。
    pub fn set_distant(&mut self, chunk: [Coord; 3], cells: &[u32; CELLS]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.set_coarse(self.queue, local, cells);
            self.grid.flush_slots_if_unbatched(self.queue);
            self.grid.mark_reflection_changed();
        }
    }

    /// 远景区块首次排队，尚无数据时避免射线把它当成露天。
    pub fn expect_distant(&mut self, chunk: [Coord; 3]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.expect_coarse(local);
            self.grid.flush_slots_if_unbatched(self.queue);
            self.grid.mark_reflection_changed();
        }
    }

    /// 离开近景后仍保留远景遮挡。
    pub fn release_fine(&mut self, chunk: [Coord; 3]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            self.grid.remove(self.queue, local);
            self.grid.mark_reflection_changed();
        }
    }

    /// 区块卸载。
    pub fn remove(&mut self, chunk: [Coord; 3]) {
        if let Some(local) = self.origin.try_chunk(chunk) {
            let loaded = self.grid.remove_coarse(local)
                || self.grid.held[self.grid.range.index(local)] == Some(local);
            self.grid.remove(self.queue, local);
            if loaded {
                self.grid.flush_slots_if_unbatched(self.queue);
                self.grid.mark_reflection_changed();
            }
        }
    }
}

impl Renderer {
    /// 现在有谁要读体素网格：最高档的倒影，或装着的附加通道。
    fn needs_grid(&self) -> bool {
        let traced =
            self.tracing().steps > 0 && self.voxel.as_ref().is_some_and(|v| v.caps().deferred);
        traced || self.effects.iter().any(|(_, e)| e.needs_grid())
    }

    /// 需要网格时返回写入口，没有就先建一个空的；没人要用时撤掉网格并返回 `None`。每帧调用。
    pub fn grid_writer(&mut self) -> Option<GridWriter<'_>> {
        if !self.needs_grid() {
            self.grid = None;
            return None;
        }
        let device = &self.screen.device;
        let level = self.quality_request().level(Item::VoxelRange);
        let range = if level.on() {
            GridRange::supported(device, self.quality_level(Item::VoxelRange))
        } else {
            GridRange::STANDARD
        };
        if self.grid.as_ref().is_some_and(|g| g.range != range) {
            self.grid = None;
        }
        let grid = self.grid.get_or_insert_with(|| {
            // 全程序一起编号：换了渲染器也要重写，装配入口靠编号认网格。
            VoxelGrid::numbered(device, NEXT_SERIAL.fetch_add(1, Ordering::Relaxed), range)
        });
        Some(GridWriter {
            grid,
            queue: &self.screen.queue,
            voxels: self.voxel.as_ref(),
            origin: self.origin,
        })
    }

    /// 倒影在体素网格里找多远、多细。步数为 0 时不找，也不建网格。
    /// `None` 按画质请求里体素反射和灯光遮挡两项。
    pub fn set_tracing(&mut self, tracing: impl Into<Option<Tracing>>) {
        self.tracing = tracing.into();
    }

    /// 现在用的步进参数。
    pub(crate) fn tracing(&self) -> Tracing {
        let asked = || {
            let items = [Item::VoxelReflection, Item::LampShadows];
            let [mirror, lamps] = items.map(|item| self.quality_level(item));
            let mut tracing = Tracing::composed(mirror, lamps);
            if let Some(grid) = self
                .grid
                .as_ref()
                .filter(|g| g.range.outer != 0 && tracing.reflects())
            {
                tracing.reach = (grid.range.outer * 8) as f32;
            }
            tracing
        };
        let own = || self.voxel.as_ref().map(|_| asked());
        self.tracing.or_else(own).unwrap_or(Tracing::OFF)
    }
}

impl VoxelGrid {
    fn mark_reflection_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// 网格重建和已驻留近景的编辑版本。远景排队、首次加载和重复上传不清空间接光。
    pub fn lighting_revision(&self) -> [u64; 2] {
        [self.serial, self.lighting_revision]
    }

    /// 体素反射历史用两项区分重建与内容变化。
    pub(crate) fn reflection_revision(&self) -> [u64; 2] {
        [self.serial, self.revision]
    }
}
