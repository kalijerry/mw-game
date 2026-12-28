//! 画面里每一片最近的东西有多远，存在 `marks` 的后几级，冰和玻璃找倒影时整段跳过空处。
//! 着色器在 `shaders/top/nearest.wgsl`，怎么用见 `shaders/top/clear_echo.wgsl`。
use super::MARKS;
use wgpu::*;

/// 最细的一级缩小 2 的几次方倍；它和第 0 级之间的几级空着不用。
const FIRST: u32 = 3;
/// 连第 0 级在内最多几级，最粗的一级一个像素盖住 256 个，够一次跳过三分之一的步数。
const LEVELS: u32 = 9;

pub(super) struct Nearest {
    first: RenderPipeline,
    next: RenderPipeline,
}

/// 各级：读深度或上一级的绑定组，和要写的这一级。
pub(super) type Steps = Vec<(BindGroup, TextureView)>;

/// `marks` 要建几级。不在画面里找倒影的档位只要第 0 级。
pub(super) fn levels(size: Extent3d, seeks: bool) -> u32 {
    let most = size.max_mips(TextureDimension::D2).min(LEVELS);
    if seeks && most > FIRST {
        most
    } else {
        1
    }
}

impl Nearest {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(include_wgsl!("../shaders/top/nearest.wgsl"));
        let make = |entry| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("nearest_vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(MARKS.into())],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            first: make("nearest_first_fs"),
            next: make("nearest_next_fs"),
        }
    }

    /// `depth` 是冰背后的深度，`lens` 是主相机的镜头参数。`marks` 只有一级时什么都不用做。
    pub fn steps(&self, device: &Device, marks: &Texture, depth: &Texture, lens: &Buffer) -> Steps {
        let level = |k| {
            marks.create_view(&TextureViewDescriptor {
                base_mip_level: k,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let group = |pipeline: &RenderPipeline, entries: &[BindGroupEntry<'_>]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("nearest"),
                layout: &pipeline.get_bind_group_layout(0),
                entries,
            })
        };
        let depth = depth.create_view(&Default::default());
        (FIRST..marks.mip_level_count())
            .map(|k| {
                let group = if k == FIRST {
                    let source = entry(0, BindingResource::TextureView(&depth));
                    group(&self.first, &[source, entry(2, lens.as_entire_binding())])
                } else {
                    let finer = level(k - 1);
                    group(
                        &self.next,
                        &[entry(1, BindingResource::TextureView(&finer))],
                    )
                };
                (group, level(k))
            })
            .collect()
    }

    pub fn run(&self, encoder: &mut CommandEncoder, steps: &Steps) {
        for (k, (group, view)) in steps.iter().enumerate() {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("nearest"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(if k == 0 { &self.first } else { &self.next });
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn entry(binding: u32, resource: BindingResource<'_>) -> BindGroupEntry<'_> {
    BindGroupEntry { binding, resource }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_or_unused_marks_keep_one_level() {
        let size = |width, height| Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        assert_eq!(levels(size(2560, 1369), true), LEVELS);
        assert_eq!(levels(size(2560, 1369), false), 1);
        assert_eq!(levels(size(7, 4), true), 1);
        assert_eq!(levels(size(16, 9), true), 5);
    }
}
