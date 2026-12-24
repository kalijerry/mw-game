//! 从 `backend` 拆出：`draw`、`report`、`wait_idle` 等。

use super::*;

impl Backend {
    pub(crate) fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        snapshot: Option<&Path>,
    ) -> Result<FrameStats, String> {
        objc2::rc::autoreleasepool(|_| {
            let t0 = Instant::now();
            let output_size = self.surface.size();
            let render_size = self.targets.render_size;
            let step = self.history.step(
                frame,
                render_size,
                output_size,
                self.metalfx.uses_temporal_jitter(),
            );
            let uniforms = SceneUniforms::build(&step, frame.seconds, self.time_of_day);

            self.hud
                .apply_textures(&self.device.raw, &out.textures_delta)?;
            let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
            let acquired = self.surface.acquire()?;

            let cmd = self
                .device
                .queue
                .commandBuffer()
                .ok_or_else(|| "创建帧 MTLCommandBuffer 失败".to_string())?;

            // 阶段 1：3D 场景（天空 + 立方体）+ 体素区块，写入同一 MRT + Depth 编码器。
            let scene_pass = make_scene_pass(&self.targets);
            let encoder = cmd
                .renderCommandEncoderWithDescriptor(&scene_pass)
                .ok_or_else(|| "创建场景 RenderCommandEncoder 失败".to_string())?;
            let cubes_drawn = self.scene.encode_scene(
                &self.device.raw,
                &encoder,
                &uniforms,
                frame,
                render_size,
            )?;
            let (chunks_drawn, voxel_triangles) =
                self.voxels.encode(&encoder, self.scene.depth_write_state());
            encoder.endEncoding();

            // 阶段 2：单命令缓冲原生 MetalFX 超分（Temporal 或 Spatial）。
            let (upscaled, display_src) = self.metalfx.encode_upscale(&cmd, &self.targets, &step);

            // 阶段 3：可选单命令缓冲原生 MetalFX 帧插值（macOS 26+，仅在 display_src 与输出尺寸一致时执行）。
            let mut mark_prev_ready = false;
            let interpolated =
                if self.frame_interpolation && (upscaled || render_size == output_size) {
                    let did = self.metalfx.encode_interpolation(
                        &cmd,
                        &self.targets,
                        display_src,
                        &step,
                        upscaled,
                    );
                    copy_texture(&cmd, display_src, &self.targets.prev_display_color)?;
                    mark_prev_ready = true;
                    did
                } else {
                    false
                };

            // 阶段 4：解析到最终 BGRA8Unorm 目标（CAMetalDrawable 或离屏纹理）。
            self.scene
                .encode_blit(&cmd, display_src, &acquired.texture, output_size)?;

            if mark_prev_ready {
                self.targets.has_prev_display = true;
            }
            self.last_interpolated = interpolated;

            // 阶段 5：原生 Metal egui HUD 叠加到同一命令缓冲。
            let hud_primitives = self.hud.encode(
                &self.device.raw,
                &cmd,
                &acquired.texture,
                output_size,
                out.pixels_per_point,
                &primitives,
            )?;

            if let Some(drawable) = &acquired.drawable {
                cmd.presentDrawable(ProtocolObject::from_ref(&**drawable));
            }
            cmd.commit();

            let gpu_ms = if let Some(path) = snapshot {
                cmd.waitUntilCompleted();
                let ms = t0.elapsed().as_secs_f32() * 1000.0;
                let (w, h, rgba) =
                    readback_rgba(&self.device.raw, &self.device.queue, &acquired.texture)?;
                write_png(path, w, h, &rgba)?;
                Some(ms)
            } else {
                None
            };

            Ok(FrameStats {
                render_size,
                output_size,
                cubes_drawn,
                chunks_drawn,
                voxel_triangles,
                hud_primitives,
                upscale_mode: self.metalfx.active_mode(),
                upscaled,
                frame_interpolated: interpolated,
                gpu_ms,
            })
        })
    }

    pub(crate) fn report(&self) -> &MetalReport {
        &self.device.report
    }

    pub(crate) fn wait_idle(&self) {
        self.device.wait_idle();
    }

    pub(crate) fn size(&self) -> [u32; 2] {
        self.surface.size()
    }

    pub(crate) fn render_size(&self) -> [u32; 2] {
        self.targets.render_size
    }

    pub(crate) fn upscale_mode(&self) -> UpscaleMode {
        self.upscale_mode
    }

    pub(crate) fn frame_interpolation(&self) -> bool {
        self.frame_interpolation
    }

    pub(crate) fn chunk_count(&self) -> usize {
        self.voxels.chunk_count()
    }

    pub(crate) fn save_pipeline_archive(&self, path: &Path) -> Result<(), String> {
        self.device.save_binary_archive(path)
    }

    pub(crate) fn read_interpolated_rgba(&self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        if !self.last_interpolated {
            return Ok(None);
        }
        self.device.wait_idle();
        let data = readback_rgba(
            &self.device.raw,
            &self.device.queue,
            &self.targets.interp_output,
        )?;
        Ok(Some(data))
    }

    pub(super) fn rebuild_targets_and_fx(&mut self) -> Result<(), String> {
        let output_size = self.surface.size();
        let render_size = compute_render_size(output_size, self.render_scale, self.upscale_mode);
        if self.targets.render_size != render_size || self.targets.output_size != output_size {
            self.targets = Targets::new(&self.device.raw, render_size, output_size)?;
            self.history.reset();
        }
        self.metalfx.configure(
            &self.device.raw,
            render_size,
            output_size,
            self.upscale_mode,
            self.frame_interpolation,
        )
    }
}
