//! 水面通道的绑定组：静止世界一对，每个会动的格子各一对，只差原点缓冲和摆放。
use super::{Behind, Planar, Rest, Water, Waves};
use crate::voxel::{sky_probe::SkyProbe, VoxelRenderer};
use wgpu::*;

/// 静止世界的原点缓冲和摆放。
pub(super) fn here(v: &VoxelRenderer) -> [&Buffer; 2] {
    [v.origins.buffer(), &v.spaces.rest]
}

impl Water {
    /// 贴图大小合适，绑定组引用的缓冲和深度也都没换。
    pub(super) fn fits(&self, v: &VoxelRenderer, color: &Texture, depth: &Texture) -> bool {
        self.behind.fits(color)
            && self.origins == *v.origins.buffer()
            && self.depth == *depth
            && self.cells == v.water.cells
    }
}

impl VoxelRenderer {
    /// 在受保护错误作用域内新建或重建水面通道长期资源。
    pub(super) fn build_water(
        &self,
        device: &Device,
        color: &Texture,
        depth: &Texture,
        old: Option<Water>,
        waves: &Waves,
    ) -> Result<Water, String> {
        mw_trace::zone!("draw.scene.water.targets");
        crate::guarded(device, || {
            let sized = old.map(|w| (w.behind, w.planar, w.probe));
            let (behind, planar, probe) =
                sized.filter(|(b, ..)| b.fits(color)).unwrap_or_else(|| {
                    let behind = Behind::new(device, color, depth, 1);
                    (behind, Planar::new(self, device), SkyProbe::new(device))
                });
            let groups = self.water_groups(device, (waves, &behind, &planar), depth, here(self));
            Water {
                rest: Rest::new(),
                behind,
                planar,
                probe,
                origins: self.origins.buffer().clone(),
                depth: depth.clone(),
                cells: self.water.cells.clone(),
                groups,
                seen_frames: 0,
                occluded: false,
            }
        })
    }

    pub(super) fn water_groups(
        &self,
        device: &Device,
        (waves, behind, planar): (&Waves, &Behind, &Planar),
        depth: &Texture,
        [origins, place]: [&Buffer; 2],
    ) -> [BindGroup; 2] {
        let [color, below, after] =
            [&behind.color, &behind.depth, depth].map(|t| t.create_view(&Default::default()));
        let cells = self.water.cells.buffers(device);
        let lamps = self
            .shadow
            .as_ref()
            .and_then(|s| s.lamps.as_ref())
            .expect("分层水面有近灯表");
        [&below, &after].map(|last| {
            let net = BindingResource::TextureView(&waves.net);
            let resources = [
                origins.as_entire_binding(),
                BindingResource::TextureView(&color),
                BindingResource::TextureView(&below),
                BindingResource::TextureView(&waves.view),
                BindingResource::Sampler(&waves.sampler),
                waves.table.as_entire_binding(),
                BindingResource::TextureView(last),
                place.as_entire_binding(),
            ];
            let entries: Vec<_> = (0..)
                .zip(
                    resources
                        .into_iter()
                        .chain(planar.resources())
                        .chain([net])
                        .chain(cells.iter().map(Buffer::as_entire_binding))
                        .chain([lamps.lamps.as_entire_binding()])
                        .chain([BindingResource::TextureView(&lamps.whole)]),
                )
                .map(|(binding, resource)| BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("water"),
                layout: &self.layouts.water,
                entries: &entries,
            })
        })
    }

    /// 给还没有的格子补建。
    pub(super) fn fill_space_groups(&mut self, device: &Device, water: &Water, depth: &Texture) {
        let Some(waves) = &self.water.waves else {
            return;
        };
        let maps = (waves, &water.behind, &water.planar);
        let missing = self.spaces.all.iter().filter(|(_, s)| s.water.is_none());
        let made: Vec<_> = missing
            .map(|(id, s)| {
                let groups = self.water_groups(device, maps, depth, s.buffers());
                (*id, groups)
            })
            .collect();
        for (id, groups) in made {
            if let Some(space) = self.spaces.all.get_mut(&id) {
                space.water = Some(groups);
            }
        }
    }
}
