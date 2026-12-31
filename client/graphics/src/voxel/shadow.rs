//! Sun shadow map resources for the tiers that cast shadows.
use super::clouds::{self, Clouds};
use crate::pipeline::DEPTH;
use wgpu::*;

/// Largest half-width in blocks any tier's near map covers; see [`Tier::shadow_map`](super::pack::Tier::shadow_map).
pub const RADIUS: f32 = 64.;
/// 远处阴影图的边长（纹素）和覆盖半径（格），只有内置高档有。
pub const FAR: (u32, f32) = (2048, 192.);

pub struct Shadow {
    /// 只有静止世界的阴影图。
    pub view: TextureView,
    /// 近处那张里不动的部分。有会动的部件要投影时才建，每帧先拷回 `view` 再往上画。
    pub still: Option<TextureView>,
    /// 远处阴影图；没有这一层时是一张 1×1 的占位贴图。
    pub far_view: TextureView,
    /// 有会动的格子时着色器改读这两张：静止世界的影子复制过来，再画上会动的部分。
    pub(super) mixed: Option<[TextureView; 2]>,
    /// 有没有远处这一层。
    pub has_far: bool,
    sampler: Sampler,
    /// 立体云的贴图，和阴影图绑在同一组。
    pub(super) clouds: Clouds,
    pub group: BindGroup,
    /// 画云图时用的同一组，不含云图自己。
    pub(super) cloud_group: BindGroup,
    /// 近处几盏灯的影子，低档以上才有。
    pub(super) lamps: Option<super::lamp_maps::LampMaps>,
    /// Map edge in texels.
    pub size: u32,
    /// Half-width in blocks the map covers.
    pub radius: f32,
}

pub(super) fn layout(device: &Device) -> BindGroupLayout {
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("voxel shadow"),
        entries: &layout_entries(),
    })
}

/// 第 3 组的各项；轻量画法的水面在它后面再接两项，见 `lite_water.rs`。
pub(super) fn layout_entries() -> Vec<BindGroupLayoutEntry> {
    let map = |binding| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Depth,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let own = [
        map(0),
        map(6),
        BindGroupLayoutEntry {
            binding: 1,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Comparison),
            count: None,
        },
    ];
    own.into_iter().chain(clouds::layout_entries()).collect()
}

fn depth_map(device: &Device, label: &str, size: u32) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: DEPTH,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC
                | TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&TextureViewDescriptor::default())
}

/// 近处、远处两张阴影图。没有远处那张时用一个纹素占位。
pub(super) fn maps(device: &Device, size: u32, has_far: bool) -> [TextureView; 2] {
    let far_size = if has_far { FAR.0 } else { 1 };
    [
        depth_map(device, "voxel shadow map", size),
        depth_map(device, "voxel far shadow map", far_size),
    ]
}

/// Depth textures and the group that samples them. `has_far` 时另建远处那张。
pub(super) fn create(
    device: &Device,
    layout: &BindGroupLayout,
    (size, radius): (u32, f32),
    has_far: bool,
    clouds: Clouds,
) -> Shadow {
    let [view, far_view] = maps(device, size, has_far);
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        compare: Some(CompareFunction::LessEqual),
        address_mode_u: AddressMode::ClampToEdge,
        address_mode_v: AddressMode::ClampToEdge,
        ..Default::default()
    });
    let [group, cloud_group] = groups(device, layout, [&view, &far_view], &sampler, &clouds);
    Shadow {
        view,
        still: None,
        far_view,
        mixed: None,
        has_far,
        sampler,
        clouds,
        group,
        cloud_group,
        lamps: None,
        size,
        radius,
    }
}

fn groups(
    device: &Device,
    layout: &BindGroupLayout,
    [near, far]: [&TextureView; 2],
    sampler: &Sampler,
    clouds: &Clouds,
) -> [BindGroup; 2] {
    [false, true].map(|drawing| {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("voxel shadow"),
            layout,
            entries: &entries([near, far], sampler, clouds, drawing),
        })
    })
}

/// 第 3 组的绑定内容；`drawing` 为真时给画云图的通道用。
fn entries<'a>(
    [near, far]: [&'a TextureView; 2],
    sampler: &'a Sampler,
    clouds: &'a Clouds,
    drawing: bool,
) -> Vec<BindGroupEntry<'a>> {
    let own = [
        BindGroupEntry {
            binding: 0,
            resource: BindingResource::TextureView(near),
        },
        BindGroupEntry {
            binding: 6,
            resource: BindingResource::TextureView(far),
        },
        BindGroupEntry {
            binding: 1,
            resource: BindingResource::Sampler(sampler),
        },
    ];
    own.into_iter().chain(clouds.entries(drawing)).collect()
}

impl Shadow {
    /// 着色器读的近处、远处两张。
    pub fn shown(&self) -> [&TextureView; 2] {
        match &self.mixed {
            Some(mixed) => mixed.each_ref(),
            None => [&self.view, &self.far_view],
        }
    }

    /// 主画面用的第 3 组内容。
    pub(super) fn entries(&self) -> Vec<BindGroupEntry<'_>> {
        entries(self.shown(), &self.sampler, &self.clouds, false)
    }

    /// 换上新尺寸的两张图，云图和灯影留着。新图是空的，调用方要让缓存重画。
    pub(super) fn refit(
        &mut self,
        device: &Device,
        layout: &BindGroupLayout,
        [view, far_view]: [TextureView; 2],
        ((size, radius), has_far): ((u32, f32), bool),
    ) {
        (self.view, self.far_view) = (view, far_view);
        (self.still, self.mixed) = (None, None);
        (self.size, self.radius, self.has_far) = (size, radius, has_far);
        self.rebind(device, layout);
    }

    /// 开关会动部分的两张图。返回是否变了；变了要重建绑定，新图还是空的。
    pub(super) fn mix(&mut self, device: &Device, on: bool) -> bool {
        if on == self.mixed.is_some() {
            return false;
        }
        self.mixed = on.then(|| {
            [&self.view, &self.far_view].map(|still| {
                let size = still.texture().width();
                depth_map(device, "mixed shadow map", size)
            })
        });
        true
    }

    /// 备好放静止影子的那张，返回是不是刚建的。
    pub(super) fn split(&mut self, device: &Device) -> bool {
        let fresh = self.still.is_none();
        if fresh {
            self.still = Some(depth_map(device, "voxel still shadow map", self.size));
        }
        fresh
    }

    /// 云图换了尺寸后重建绑定。
    pub(super) fn rebind(&mut self, device: &Device, layout: &BindGroupLayout) {
        let views = self.shown();
        [self.group, self.cloud_group] = groups(device, layout, views, &self.sampler, &self.clouds);
    }
}

/// Depth-only pipeline that fills a shadow map; `entry` picks which one.
/// `cut` 是按贴图镂空的片元入口，只有画草叶时才要。
pub(super) fn pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    (entry, cut): (&str, Option<&str>),
    buffers: &[VertexBufferLayout],
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel shadow"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some(entry),
            buffers,
            compilation_options: Default::default(),
        },
        primitive: PrimitiveState {
            cull_mode: cut.is_none().then_some(Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: DepthBiasState {
                constant: 2,
                slope_scale: 2.,
                clamp: 0.,
            },
        }),
        multisample: MultisampleState::default(),
        fragment: cut.map(|entry| FragmentState {
            module,
            entry_point: Some(entry),
            targets: &[],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

impl super::pipeline_set::Layouts {
    /// 低档和高档要用的阴影图，基础档没有。
    pub fn shadow_map(
        &self,
        device: &Device,
        queue: &Queue,
        pack: &super::pack::ShaderPack,
    ) -> Option<Shadow> {
        let area = pack.scene.shadow_map()?;
        let caps = pack.caps();
        let clouds = Clouds::new(device, queue, caps.cloud_sheet, caps.deferred);
        let has_far = pack.scene.far_shadow(caps);
        let mut shadow = create(device, &self.shadow, area, has_far, clouds);
        let lamps = || super::lamp_maps::LampMaps::new(device, &self.lamps);
        shadow.lamps = caps.deferred.then(lamps);
        Some(shadow)
    }

    /// 云图换了尺寸后重建第 3 组。
    pub fn bind_shadow(&self, device: &Device, shadow: &mut Shadow) {
        shadow.rebind(device, &self.shadow);
    }
}
