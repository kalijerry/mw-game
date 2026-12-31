//! 最高档的几何贴图：不透明物体先写颜色、形状、受光和材质，再由一个全屏通道统一打光。
//! 着色器在 `shaders/top/`。全程单采样，锯齿交给时域抗锯齿。
use super::pipeline_set::Layouts;
use super::{geometry_group, VoxelRenderer};
use crate::effect::GeometryInputs;
use crate::gpu_timer::GpuTimer;
use crate::grid::VoxelGrid;
use crate::pipeline::{Output, DEPTH};
use crate::targets;
use mw_scene::voxel::daylight::Daylight;
use wgpu::*;
mod draw_solid;
pub(super) mod reflection_depth;

/// 四张贴图的格式，各四字节。
///
/// 0 显示空间的颜色，a 是面法线编号除以 255（255 表示转过角度，看像素法线）；1 折成正方形的像素法线（xy）、遮蔽（z，含缝隙）和凹凸的自阴影（a）；
/// 2 天光、方块光、发光（开方，1 是 64 倍）、透光；3 粗糙度、金属、灯的高光（开方，1 是 16 倍）、湿润（0.5 湿透，1 积水）。
pub(super) const LAYERS: [TextureFormat; 4] = [
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgb10a2Unorm,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
];
/// 一套按绘制尺寸建的几何贴图。
pub(super) struct Geometry {
    size: [u32; 2],
    pub layers: [TextureView; LAYERS.len()],
    /// 半分辨率的雾。
    pub air: super::air::Half,
    /// 场景深度贴图换新时要跟着重建。
    depth: Texture,
    reflection_depth: Option<reflection_depth::Tiles>,
    pub(super) hit_history: Option<Buffer>,
    /// 各层和深度，换间接受光时用来重建绑定组。
    pub(super) views: Vec<TextureView>,
    pub group: BindGroup,
}

/// 写几何贴图的管线，画区块和动态模型。`vs`、`fs` 是顶点和片元入口。
pub(super) fn solid_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    (vs, fs): (&str, &str),
    buffers: &[VertexBufferLayout],
) -> RenderPipeline {
    let targets = LAYERS.map(|format| Some(format.into()));
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel solid"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some(vs),
            buffers,
            compilation_options: Default::default(),
        },
        primitive: PrimitiveState {
            cull_mode: Some(Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(depth_state(true, CompareFunction::LessEqual)),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some(fs),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

/// 全屏打光的管线。三角形画在最远处，深度测试只放过已经画了东西的像素。
pub(super) fn light_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    output: Output,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel light"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("light_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: Some(depth_state(false, CompareFunction::Greater)),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("light_fs"),
            targets: &[Some(output.format.into())],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

fn depth_state(write: bool, compare: CompareFunction) -> DepthStencilState {
    DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

impl Geometry {
    pub fn new(
        device: &Device,
        layouts: &Layouts,
        size: [u32; 2],
        depth: TextureView,
        build_reflection_depth: bool,
        build_hit_history: bool,
    ) -> Self {
        let layers = LAYERS.map(|format| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING;
            targets::texture(device, "geometry layer", size, output, usage)
                .create_view(&Default::default())
        });
        let views: Vec<_> = layers.iter().cloned().chain([depth.clone()]).collect();
        let reflection_depth = layouts
            .reflection_depth
            .as_ref()
            .filter(|_| build_reflection_depth)
            .map(|layout| layout.tiles(device, size, &depth));
        let hit_history = (build_hit_history && layouts.hit_fallback.is_some())
            .then(|| super::hit_history::buffer(device, size))
            .flatten();
        let group = geometry_group::group(
            device,
            &layouts.geometry,
            &views,
            None,
            None,
            reflection_depth
                .as_ref()
                .map(|tiles| &tiles.view)
                .or_else(|| {
                    layouts
                        .reflection_depth
                        .as_ref()
                        .map(|layout| &layout.fallback)
                }),
            hit_history.as_ref().or(layouts.hit_fallback.as_ref()),
        );
        Self {
            size,
            layers,
            air: layouts.air.half(device, size),
            depth: depth.texture().clone(),
            reflection_depth,
            hit_history,
            views,
            group,
        }
    }

    pub(super) fn reflection_depth_view<'a>(
        &'a self,
        layouts: &'a Layouts,
    ) -> Option<&'a TextureView> {
        self.reflection_depth
            .as_ref()
            .map(|tiles| &tiles.view)
            .or_else(|| {
                layouts
                    .reflection_depth
                    .as_ref()
                    .map(|layout| &layout.fallback)
            })
    }
}

impl VoxelRenderer {
    /// 绘制尺寸要变了：放掉按旧尺寸建的贴图和引用着它们的绑定组，下一次画时按需重建。
    pub(crate) fn release_sized(&mut self, device: &Device) {
        self.geometry = None;
        self.clear = None;
        self.spaces.all.values_mut().for_each(|s| s.clear = None);
        self.release_water();
        self.lite_water.release();
        self.release_clouds(device);
    }

    /// 让几何贴图符合绘制尺寸和深度贴图。
    pub(crate) fn fit_geometry(&mut self, device: &Device, size: [u32; 2], depth: &Texture) {
        let fits = |g: &Geometry| g.size == size && g.depth == *depth;
        if !self.geometry.as_ref().is_some_and(fits) {
            let made = Geometry::new(
                device,
                &self.layouts,
                size,
                depth.create_view(&Default::default()),
                matches!(
                    self.tier(),
                    super::pack::Tier::High | super::pack::Tier::Top | super::pack::Tier::Cinema
                ),
                matches!(
                    self.tier(),
                    super::pack::Tier::Top | super::pack::Tier::Cinema
                ),
            );
            self.geometry = Some(made);
        }
    }

    /// 用主相机最终的不透明深度更新反射的最近深度层级。
    pub(crate) fn build_reflection_depth(&self, encoder: &mut CommandEncoder) -> bool {
        let Some((layout, tiles)) = self.layouts.reflection_depth.as_ref().zip(
            self.geometry
                .as_ref()
                .and_then(|g| g.reflection_depth.as_ref()),
        ) else {
            return false;
        };
        layout.record(encoder, tiles);
        true
    }

    fn begin_solid<'e>(
        &self,
        encoder: &'e mut CommandEncoder,
        depth: &TextureView,
        clear: bool,
    ) -> Option<RenderPass<'e>> {
        let geometry = self.geometry.as_ref()?;
        let attachments = geometry.layers.each_ref().map(|view| {
            Some(RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: Operations {
                    load: if clear {
                        LoadOp::Clear(Color::TRANSPARENT)
                    } else {
                        LoadOp::Load
                    },
                    store: StoreOp::Store,
                },
            })
        });
        let load = if clear {
            LoadOp::Clear(1.)
        } else {
            LoadOp::Load
        };
        Some(encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("solid"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(Operations {
                    load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        }))
    }
}
