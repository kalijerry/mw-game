//! 建灯影的图和缓冲。
use super::bindings::bind;
use super::movers::{self, MoverMaps};
use super::pick::Roster;
use super::{LampMaps, Layout, BYTES, LAMPS, STRIDE};
use crate::voxel::batch::BatchPlan;
use crate::voxel::select::{self, NearFar};
use crate::voxel::stained::Stained;
use wgpu::*;

impl LampMaps {
    /// 染色图换新后重建绑定。
    pub fn rebind(&mut self, device: &Device, layout: &BindGroupLayout) {
        self.group = bind(
            device,
            layout,
            (&self.lamps, &self.whole, &self.stained.shown),
        );
    }

    pub fn new(device: &Device, layout: &Layout) -> Self {
        let texture = movers::texture(device, "voxel lamp shadow maps");
        let layers = LAMPS as u32 * 6;
        let buffer = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let faces = buffer("voxel lamp faces", STRIDE * u64::from(layers));
        let lamps = buffer("voxel lamps", BYTES);
        let face_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("lamp face"),
            layout: &layout.face,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &faces,
                    offset: 0,
                    size: BufferSize::new(STRIDE),
                }),
            }],
        });
        let whole = texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        let stained = Stained::new(device);
        let group = bind(device, &layout.maps, (&lamps, &whole, &stained.shown));
        Self {
            layers: (0..layers).map(|k| movers::layer(&texture, k)).collect(),
            movers: MoverMaps::default(),
            faces,
            face_group,
            lamps,
            whole,
            group,
            beams: None,
            ray_heights: None,
            ray_lights: Default::default(),
            control: [0.; 4],
            stained,
            roster: Roster::default(),
            order: NearFar::default(),
            plan: BatchPlan::default(),
            scratch: select::Scratch::default(),
        }
    }
}

impl crate::Renderer {
    /// 灯影这一帧怎么画：近处的灯是不是另有射线核对，会动的东西要不要投影。
    pub(crate) fn lamp_shadow_mode(&self, tracing: crate::grid::Tracing) -> (bool, bool) {
        let rays = self.grid.is_some() && tracing.steps > 0 && tracing.lamps > 0;
        (
            rays,
            self.quality_level(crate::caps::Item::ActorShadows).on(),
        )
    }
}
