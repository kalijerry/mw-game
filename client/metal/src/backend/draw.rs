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
            self.shots.poll();
            if let Some(next_origin) = self.origin.follow(frame.eye) {
                self.origin = next_origin;
            }
            let output_size = self.surface.size();
            let render_size = self.targets.render_size;
            let step = self.history.step(
                frame,
                self.origin,
                render_size,
                output_size,
                self.metalfx.uses_temporal_jitter(),
            );
            let sky = SceneUniforms::resolve_sky(self.time_of_day, self.sky_override);
            let sun_dir = glam::Vec3::from(sky.sun_dir).normalize_or_zero();
            let cubes = self
                .scene
                .prepare_cubes(&self.device.raw, frame, self.origin)?;

            self.hud
                .apply_textures(&self.device.raw, &out.textures_delta)?;
            let primitives = ctx.tessellate(out.shapes, out.pixels_per_point);
            let acquired = self.surface.acquire()?;

            let cmd = self
                .device
                .queue
                .commandBuffer()
                .ok_or_else(|| "创建帧 MTLCommandBuffer 失败".to_string())?;

            // 阶段 0：方向光阴影深度通道（关闭或太阳位于地平线下时自动跳过）。
            let (unit_vb, unit_ib) = self.scene.unit_buffers();
            let shadow_cubes = cubes
                .as_ref()
                .map(|(count, ibuf)| (unit_vb, unit_ib, ibuf.as_ref(), *count));
            self.shadow.encode(
                &self.device.raw,
                &cmd,
                step.eye,
                sun_dir,
                self.origin,
                &self.world_voxels,
                shadow_cubes,
            )?;

            let weather_params = self.weather.weather_params();
            let env = SceneEnv {
                light_vp: self.shadow.light_vp(),
                shadow_params: self.shadow.uniform_params(sun_dir.y, weather_params[0]),
                weather_params,
                water_params: self.water_fx.state().to_scene_params(),
                cloud_params: self.weather.cloud_params(sky.daylight),
            };
            let uniforms = SceneUniforms::build(&step, frame.seconds, sky, self.fog, &env);

            // 阶段 1：3D 场景（天空 + 云层 + 立方体）+ 旧体素通道 + 分层世界体素 + 雨雪粒子。
            let scene_pass = make_scene_pass(&self.targets);
            let encoder = cmd
                .renderCommandEncoderWithDescriptor(&scene_pass)
                .ok_or_else(|| "创建场景 RenderCommandEncoder 失败".to_string())?;
            self.scene.encode_sky(&encoder, &uniforms, render_size);
            self.weather.encode_clouds(&encoder, &uniforms);
            let (cubes_drawn, moving_cubes_drawn) = self.scene.encode_cubes(
                &encoder,
                &uniforms,
                self.shadow.texture(),
                cubes.as_ref(),
                frame.moving.len(),
                self.wireframe,
            );
            let (chunks_drawn, legacy_tris) =
                self.voxels
                    .encode(&encoder, self.scene.depth_write_state(), self.wireframe);
            let (world_chunks_drawn, opaque_tris, translucent_tris) = self.world_voxels.encode(
                &encoder,
                self.origin,
                frame.eye,
                self.hand_lamp,
                self.shadow.texture(),
                self.wireframe,
            );
            self.encode_world_fx(&encoder, frame.eye);
            self.weather.encode_rain(&encoder, &uniforms);
            encoder.endEncoding();

            // 阶段 1.5：水下/熔岩浸没屏幕后处理（未浸没时零拷贝零绘制）。
            self.water_fx.encode(
                &self.device.raw,
                &cmd,
                &self.targets,
                frame.seconds,
                frame.eye.y as f32,
                step.far,
                step.aspect,
                sky.daylight,
            )?;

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

            // 阶段 4.5：第一人称手部与手持模型（独立深度，位于超分解析之后、HUD 之前）。
            self.hand.encode(
                &self.device.raw,
                &cmd,
                &acquired.texture,
                output_size,
                &uniforms,
            )?;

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

            // 阶段 6：若有异步排队截图且本帧未同步截图，在同一命令缓冲末尾编码拷贝。
            let async_shot = if snapshot.is_none() {
                self.shots.pop_request()
            } else {
                None
            };
            if let Some(async_path) = async_shot {
                self.shots
                    .encode_copy(&self.device.raw, &cmd, &acquired.texture, async_path)?;
            }

            if let Some(drawable) = &acquired.drawable {
                cmd.presentDrawable(ProtocolObject::from_ref(&**drawable));
            }
            cmd.commit();

            let gpu_ms = if let Some(path) = snapshot {
                cmd.waitUntilCompleted();
                let ms = t0.elapsed().as_secs_f32() * 1000.0;
                match readback_rgba(&self.device.raw, &self.device.queue, &acquired.texture) {
                    Ok((w, h, rgba)) => {
                        let write_res = write_png(path, w, h, &rgba);
                        self.shots.record_outcome(ShotOutcome {
                            path: path.to_path_buf(),
                            width: w,
                            height: h,
                            result: write_res.clone(),
                        });
                        write_res?;
                        Some(ms)
                    }
                    Err(err) => {
                        self.shots.record_outcome(ShotOutcome {
                            path: path.to_path_buf(),
                            width: output_size[0],
                            height: output_size[1],
                            result: Err(err.clone()),
                        });
                        return Err(err);
                    }
                }
            } else {
                None
            };

            Ok(FrameStats {
                render_size,
                output_size,
                cubes_drawn,
                moving_cubes_drawn,
                chunks_drawn,
                voxel_triangles: legacy_tris + opaque_tris + translucent_tris,
                world_chunks_drawn,
                translucent_triangles: translucent_tris,
                hud_primitives,
                upscale_mode: self.metalfx.active_mode(),
                upscaled,
                frame_interpolated: interpolated,
                shadow_redraws: self.shadow.stats().redraws,
                gpu_ms,
            })
        })
    }

    pub(crate) fn report(&self) -> &MetalReport {
        &self.device.report
    }

    pub(crate) fn wait_idle(&self) {
        self.shots.wait_pending();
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
