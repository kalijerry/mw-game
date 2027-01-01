//! 从 `surface_array` 拆出：`bind`、`compute`、`textures` 等。

use super::*;
mod brushed_metal;

impl SurfaceStore {
    /// 算出各级像素并上传，返回颜色和材质合在一起的绑定组。
    pub(super) fn bind(
        &self,
        device: &Device,
        queue: &Queue,
        layout: &BindGroupLayout,
        (tiles, movers, table): (&TileArray, &Buffer, &Table),
        [material, detail]: [[Texture; PAGES]; 2],
    ) -> BindGroup {
        for (n, layers) in pages(&self.layers, self.per_page).into_iter().enumerate() {
            for (k, batch) in layers.chunks(BATCH).enumerate() {
                for (i, mut made) in self.compute(batch).into_iter().enumerate() {
                    brushed_metal::mark(&mut made.detail, &batch[i], self.size as usize);
                    let layer = (k * BATCH + i) as u32;
                    self.upload(queue, &material[n], layer, &made.material);
                    self.upload(queue, &detail[n], layer, &made.detail);
                }
                // 每批提交一次，中转内存不会攒到整个包那么大。
                queue.submit([]);
            }
        }
        let [material, detail] = [material, detail].map(|pages| pages.each_ref().map(array_view));
        let mut entries = tiles.entries();
        entries.extend(bound(MATERIAL, &material));
        entries.extend(bound(DETAIL, &detail));
        entries.push(table.binding());
        entries.push(BindGroupEntry {
            binding: super::super::movers::BINDING,
            resource: movers.as_entire_binding(),
        });
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("tiles with surfaces"),
            layout,
            entries: &entries,
        })
    }

    /// 一批层的各级像素，分给几个线程算。
    pub(super) fn compute(&self, batch: &[(Surface, Vec<u8>)]) -> Vec<SurfaceMips> {
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let share = batch.len().div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            let workers: Vec<_> = batch
                .chunks(share)
                .map(|part| {
                    scope.spawn(move || {
                        let made = part.iter().map(|(s, cover)| mips(s, cover, self.size));
                        made.collect::<Vec<_>>()
                    })
                })
                .collect();
            let done = workers
                .into_iter()
                .map(|w| w.join().expect("材质图计算线程"));
            done.flatten().collect()
        })
    }

    pub(super) fn textures(&self, device: &Device) -> [Texture; PAGES] {
        pages(&self.layers, self.per_page).map(|p| page(device, "surfaces", self.size, p.len()))
    }

    pub(super) fn upload(&self, queue: &Queue, texture: &Texture, layer: u32, levels: &[Vec<u8>]) {
        for (mip_level, data) in levels.iter().enumerate() {
            let side = (self.size >> mip_level).max(1);
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture,
                    mip_level: mip_level as u32,
                    origin: Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

impl Surfaces {
    pub fn write_cover(&mut self, queue: &Queue, cover: &mw_scene::voxel::rain::RainCover) -> bool {
        let Some(table) = &mut self.table else {
            return false;
        };
        table.update(queue, cover);
        true
    }
}
