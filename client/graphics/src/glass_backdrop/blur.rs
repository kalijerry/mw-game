//! 在显示色空间缩小、模糊世界贴图。仅当面板请求背景取样时才分配贴图和录制通道。

use crate::guarded;
use crate::pipeline::Output;
use crate::targets::Image;
use egui::TextureId;
use wgpu::*;

const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

struct BlurImages {
    key: ([u32; 2], Option<TextureFormat>),
    copy: Option<Image>,
    small: Image,
    blurred: Image,
}

impl BlurImages {
    fn new(device: &Device, key: ([u32; 2], Option<TextureFormat>)) -> Self {
        let (size, copy_format) = key;
        let small_size = size.map(|edge| edge.div_ceil(4));
        let small = |label| {
            Image::with(
                device,
                label,
                small_size,
                Output {
                    format: FORMAT,
                    samples: 1,
                },
                TextureUsages::TEXTURE_BINDING,
            )
        };
        Self {
            key,
            copy: copy_format.map(|format| {
                Image::with(
                    device,
                    "glass backdrop world copy",
                    size,
                    Output { format, samples: 1 },
                    TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
                )
            }),
            small: small("glass backdrop downsampled"),
            blurred: small("glass backdrop filtered"),
        }
    }
}

pub(super) struct Blur {
    reduce: RenderPipeline,
    filter: RenderPipeline,
    sampler: Sampler,
    images: Option<BlurImages>,
    texture_id: Option<TextureId>,
}

impl Blur {
    pub(super) fn new(device: &Device) -> Self {
        let shader = device.create_shader_module(include_wgsl!("blur.wgsl"));
        Self {
            reduce: pipeline(device, &shader, "reduce"),
            filter: pipeline(device, &shader, "blur"),
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            images: None,
            texture_id: None,
        }
    }

    pub(super) fn record(
        &mut self,
        device: &Device,
        hud: &mut egui_wgpu::Renderer,
        encoder: &mut CommandEncoder,
        world: &TextureView,
    ) -> Result<TextureId, String> {
        let world_texture = world.texture();
        let size = world_texture.size();
        let copy_format = (!world_texture
            .usage()
            .contains(TextureUsages::TEXTURE_BINDING))
        .then(|| world_texture.format());
        let key = ([size.width, size.height], copy_format);
        if self.images.as_ref().is_none_or(|images| images.key != key) {
            let images = guarded(device, || BlurImages::new(device, key))?;
            let id = guarded(device, || {
                if let Some(id) = self.texture_id {
                    hud.update_egui_texture_from_wgpu_texture(
                        device,
                        &images.blurred.view,
                        FilterMode::Linear,
                        id,
                    );
                    id
                } else {
                    hud.register_native_texture(device, &images.blurred.view, FilterMode::Linear)
                }
            })?;
            self.texture_id = Some(id);
            self.images = Some(images);
        }
        let images = self.images.as_ref().unwrap();
        let source = if let Some(copy) = &images.copy {
            encoder.copy_texture_to_texture(
                world_texture.as_image_copy(),
                copy.texture.as_image_copy(),
                size,
            );
            &copy.view
        } else {
            world
        };
        self.draw(device, encoder, source, &images.small.view, &self.reduce);
        self.draw(
            device,
            encoder,
            &images.small.view,
            &images.blurred.view,
            &self.filter,
        );
        Ok(self.texture_id.unwrap())
    }

    pub(super) fn free(self, hud: &mut egui_wgpu::Renderer) {
        if let Some(id) = self.texture_id {
            hud.free_texture(&id);
        }
    }

    fn draw(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        from: &TextureView,
        to: &TextureView,
        pipeline: &RenderPipeline,
    ) {
        let layout = pipeline.get_bind_group_layout(0);
        let bindings = device.create_bind_group(&BindGroupDescriptor {
            label: Some("glass backdrop source"),
            layout: &layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(from),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("glass backdrop"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: to,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn pipeline(device: &Device, shader: &ShaderModule, fragment: &str) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("glass backdrop"),
        layout: None,
        vertex: VertexState {
            module: shader,
            entry_point: Some("fullscreen"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some(fragment),
            targets: &[Some(FORMAT.into())],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}
