//! 从 `xess` 拆出：`hand_over`、`depth_barrier`、`upscaler_xess`。

use super::*;

/// 把贴图交给库之前，在 `wgpu` 这边写好结果的初值，并转到约定的用途。
pub(super) fn hand_over(encoder: &mut CommandEncoder, images: &Images) {
    // `wgpu` 看不到底层的写入。先清一遍，否则它会在第一次读取前把结果清成黑色。
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("upscale result"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view: &images.views[4],
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Color::BLACK),
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    let textures = images
        .views
        .iter()
        .chain(&images.exposure)
        .map(TextureView::texture);
    encoder.transition_resources(
        std::iter::empty(),
        textures.enumerate().map(|(at, texture)| TextureTransition {
            texture,
            selector: None,
            state: if at == 4 {
                TextureUses::STORAGE_WRITE_ONLY
            } else {
                TextureUses::RESOURCE
            },
        }),
    );
}

/// `wgpu` 读深度时用的布局和库要求的不同，录制前后各换一次。
pub(super) fn depth_barrier(
    device: &ash::Device,
    commands: vk::CommandBuffer,
    depth: &Picture,
    back: bool,
) {
    let mut layouts = [
        vk::ImageLayout::DEPTH_STENCIL_READ_ONLY_OPTIMAL,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    ];
    if back {
        layouts.reverse();
    }
    let barrier = vk::ImageMemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::SHADER_READ)
        .dst_access_mask(vk::AccessFlags::SHADER_READ)
        .old_layout(layouts[0])
        .new_layout(layouts[1])
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(depth.image)
        .subresource_range(depth.range);
    let any = vk::PipelineStageFlags::ALL_COMMANDS;
    // SAFETY: 命令缓冲正在录制，贴图此刻处于 `layouts[0]`。
    unsafe {
        device.cmd_pipeline_barrier(commands, any, any, Default::default(), &[], &[], &[barrier]);
    }
}

impl Upscaler for Xess {
    fn release(&mut self, _: &Queue) {
        // 库自己录的命令还读着这些贴图，要等显卡做完才能放手。
        if self.idle().is_ok() {
            self.images = None;
        }
    }

    fn resize(&mut self, _: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.ready = self.fit(render, display);
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let [input, _] = self.ready.clone()?;
        let context = self.context.ok_or("XeSS-SR 还没有创建")?;
        if self.linear != i.exposure.is_some()
            || i.exposure.is_some_and(|t| {
                t.width() != 1 || t.height() != 1 || t.format() != TextureFormat::R16Float
            })
        {
            return Err("XeSS-SR 的曝光贴图与颜色模式不匹配".into());
        }
        if !self.images.as_ref().is_some_and(|own| own.matches(i)) {
            self.idle()?;
            self.images = Some(Images::new(i));
        }
        let images = self.images.as_ref().ok_or("贴图没有备好")?;
        let params = Execute {
            color: Images::picture(&images.views[0])?,
            velocity: Images::picture(&images.views[1])?,
            depth: Images::picture(&images.views[2])?,
            exposure: images
                .exposure
                .as_ref()
                .map(Images::picture)
                .transpose()?
                .unwrap_or_default(),
            responsive: Images::picture(&images.views[3])?,
            output: Images::picture(&images.views[4])?,
            jitter: i.jitter,
            exposure_scale: 1.,
            reset: u32::from(i.reset),
            input,
            ..Default::default()
        };
        hand_over(encoder, images);
        let mut own = self.device.create_command_encoder(&Default::default());
        let execute = self.library.api.execute;
        // SAFETY: 参数里的贴图由 `self.images` 留到显卡做完，已转到约定的布局；
        // `own` 是新建的，里面只有这些底层命令。
        unsafe {
            let hal = self.device.as_hal::<Vulkan>().ok_or("不是 Vulkan 设备")?;
            own.as_hal_mut::<Vulkan, _, _>(|e| {
                let commands = e.ok_or("拿不到底层命令缓冲")?.raw_handle();
                depth_barrier(hal.raw_device(), commands, &params.depth, false);
                check("放大", execute(context, commands, &params))?;
                depth_barrier(hal.raw_device(), commands, &params.depth, true);
                Ok::<_, String>(())
            })?;
        }
        Ok(Some(own.finish()))
    }
}
