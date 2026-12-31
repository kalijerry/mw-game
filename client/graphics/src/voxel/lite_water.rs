//! 轻量画法水面读的水下画面。
//!
//! 标准档的水面要知道水有多深、在画面里找岸边的倒影。主通道画完天空和叠加层就结束，把场景
//! 颜色复制一份，再开第二个通道（颜色接着画，深度只读）画半透明方块和半透明特效。着色器读的
//! 那两张接在第 3 组后面（绑定 10、11，见 `shaders/lite/water.wgsl`）；不需要时绑一个纹素的
//! 占位图：颜色全黑，深度为 1。
use super::effects::Effects;
use super::{shadow, VoxelRenderer};
use crate::gpu_timer::GpuTimer;
use crate::pipeline::DEPTH;
use crate::targets::Targets;
use wgpu::*;

/// 水下画面在第 3 组里的编号：颜色和深度。
const BINDINGS: [u32; 2] = [10, 11];

#[derive(Default)]
pub(super) struct LiteWater {
    /// 画水之前的场景颜色，与场景同样大。
    copy: Option<(Texture, TextureView)>,
    /// 占位的颜色和深度。
    blank: Option<[TextureView; 2]>,
    /// 这一帧画半透明方块用的第 3 组。
    group: Option<BindGroup>,
    /// 这一帧是不是分两个通道画。
    split: bool,
}

impl LiteWater {
    /// 放掉按绘制尺寸建的东西。
    pub(super) fn release(&mut self) {
        self.copy = None;
        self.group = None;
        self.split = false;
    }
}

/// 第 3 组加上水下画面的布局。
pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let samples = [
        TextureSampleType::Float { filterable: true },
        TextureSampleType::Depth,
    ];
    let own = BINDINGS
        .into_iter()
        .zip(samples)
        .map(|(binding, sample_type)| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type,
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        });
    let entries: Vec<_> = shadow::layout_entries().into_iter().chain(own).collect();
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("voxel lite water"),
        entries: &entries,
    })
}

fn texture(
    device: &Device,
    size: Extent3d,
    format: TextureFormat,
    usage: TextureUsages,
) -> (Texture, TextureView) {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("lite water"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: usage | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    (texture, view)
}

/// 两张占位图。颜色新建时就是全零；深度清成 1。
fn blank(device: &Device, encoder: &mut CommandEncoder) -> [TextureView; 2] {
    let size = Extent3d::default();
    let color = texture(
        device,
        size,
        TextureFormat::Rgba8Unorm,
        TextureUsages::empty(),
    );
    let depth = texture(device, size, DEPTH, TextureUsages::RENDER_ATTACHMENT);
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("lite water blank"),
        color_attachments: &[],
        depth_stencil_attachment: crate::pipeline::depth_attachment(&depth.1, StoreOp::Store),
        ..Default::default()
    });
    [color.1, depth.1]
}

impl VoxelRenderer {
    /// 正在用的画法要不要读场景颜色：是的话场景不能直接画到窗口。
    pub(crate) fn reads_scene(&self) -> bool {
        self.caps().lite && self.shown().has(Effects::WATER) && self.pack.scene.echoes()
    }

    /// 这一帧半透明的部分是不是另开通道画。
    pub(crate) fn wading(&self) -> bool {
        self.lite_water.split
    }

    /// 定下这一帧分不分通道，备好第 3 组。在云图和阴影图备好之后、主通道之前调用。
    pub(crate) fn prepare_lite_water(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        images: &Targets,
    ) {
        let scene = images.scene.as_ref().filter(|_| {
            self.reads_scene() && self.sheets().wet && images.depth.texture.sample_count() == 1
        });
        let lite = self.caps().lite;
        let water = &mut self.lite_water;
        water.split = scene.is_some();
        match scene {
            Some(scene) => {
                let (size, format) = (scene.texture.size(), scene.texture.format());
                let fits =
                    |c: &(Texture, TextureView)| c.0.size() == size && c.0.format() == format;
                if !water.copy.as_ref().is_some_and(fits) {
                    let usage = TextureUsages::COPY_DST;
                    water.copy = Some(texture(device, size, format, usage));
                }
            }
            None => water.copy = None,
        }
        water.group = None;
        let Some(shadow) = self.shadow.as_ref().filter(|_| lite) else {
            return;
        };
        if water.blank.is_none() {
            water.blank = Some(blank(device, encoder));
        }
        let seen = match (&water.copy, &water.blank) {
            (Some((_, copy)), _) => [copy, &images.depth.view],
            (None, Some([color, depth])) => [color, depth],
            (None, None) => return,
        };
        let mut entries = shadow.entries();
        entries.extend(
            BINDINGS
                .into_iter()
                .zip(seen)
                .map(|(binding, view)| BindGroupEntry {
                    binding,
                    resource: BindingResource::TextureView(view),
                }),
        );
        water.group = Some(device.create_bind_group(&BindGroupDescriptor {
            label: Some("voxel lite water"),
            layout: &self.layouts.wade,
            entries: &entries,
        }));
    }

    /// 轻量画法的半透明管线要换上带水下画面的第 3 组。
    pub(super) fn bind_lite_water(&self, pass: &mut RenderPass<'_>) {
        if let Some(group) = &self.lite_water.group {
            pass.set_bind_group(3, group, &[]);
        }
    }

    /// 复制场景颜色，再开通道画半透明的部分。不分通道的帧什么也不做。
    pub(crate) fn draw_lite_water(
        &self,
        encoder: &mut CommandEncoder,
        images: &Targets,
        single: &TextureView,
        timer: Option<&GpuTimer>,
    ) {
        let (true, Some(scene), Some((copy, _))) =
            (self.wading(), &images.scene, &self.lite_water.copy)
        else {
            return;
        };
        encoder.copy_texture_to_texture(
            scene.texture.as_image_copy(),
            copy.as_image_copy(),
            copy.size(),
        );
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("lite water"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: single,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            // 不给读写方式就是只读，着色器才能同时读它。
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &images.depth.view,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if let Some(t) = timer {
            t.open(&mut pass);
        }
        self.draw_clear_and_effects(&mut pass, timer);
    }
}
