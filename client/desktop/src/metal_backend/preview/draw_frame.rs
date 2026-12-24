//! 从 `preview` 拆出：`draw_frame`。

use super::*;

impl LivePreview {
    pub(super) fn draw_frame(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().min(0.1);
        self.last_tick = now;
        let forward = Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let speed = 7.5 * dt;
        if self.keys.contains(&KeyCode::KeyW) {
            self.eye += forward * speed;
        }
        if self.keys.contains(&KeyCode::KeyS) {
            self.eye -= forward * speed;
        }
        if self.keys.contains(&KeyCode::KeyD) {
            self.eye += right * speed;
        }
        if self.keys.contains(&KeyCode::KeyA) {
            self.eye -= right * speed;
        }
        if self.keys.contains(&KeyCode::Space) {
            self.eye.y += speed;
        }
        if self.keys.contains(&KeyCode::ShiftLeft) {
            self.eye.y -= speed;
        }

        let report = self.gpu.report().clone();
        let raw = self.gui.take_egui_input(&self.window);
        let ctx = self.gui.egui_ctx().clone();
        let (mut mode, mut scale, mut interp) = (self.mode, self.scale, self.interp);
        let (stats, frame_ms, interp_err) =
            (self.last_stats, self.last_frame_ms, self.interp_err.clone());
        let out = ctx.run_ui(raw, |ui| {
            egui::Window::new("原生 Metal / MetalFX 预览")
                .default_pos(egui::pos2(16.0, 16.0))
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "设备: {} ({} / {})",
                        report.device_name, report.metal_family, report.apple_gpu_family
                    ));
                    ui.horizontal(|ui| {
                        ui.label("MetalFX:");
                        ui.selectable_value(&mut mode, UpscaleMode::Off, "Off");
                        ui.selectable_value(
                            &mut mode,
                            UpscaleMode::MetalFxTemporal,
                            "MetalFX Temporal",
                        );
                        ui.selectable_value(
                            &mut mode,
                            UpscaleMode::MetalFxSpatial,
                            "MetalFX Spatial",
                        );
                    });
                    ui.add(egui::Slider::new(&mut scale, 0.50..=1.0).text("渲染比例"));
                    ui.add_enabled_ui(report.metalfx_frame_interpolation, |ui| {
                        ui.checkbox(&mut interp, "MetalFX 帧插值 (macOS 26+)");
                    });
                    if let Some(err) = &interp_err {
                        ui.colored_label(egui::Color32::LIGHT_RED, err);
                    }
                    let ms = stats.gpu_ms.unwrap_or(frame_ms);
                    ui.label(format!(
                        "分辨率: {}x{} -> {}x{} | 耗时: {:.2} ms | 超分={} 插帧={}",
                        stats.render_size[0],
                        stats.render_size[1],
                        stats.output_size[0],
                        stats.output_size[1],
                        ms,
                        stats.upscaled,
                        stats.frame_interpolated
                    ));
                    ui.separator();
                    ui.small("操作: WASD / Space / Shift 移动，鼠标拖拽视角，Esc 退出");
                    ui.small("完整玩法与光影包仍由默认 --backend=wgpu 提供；去掉 --backend=metal 重启即可回退。");
                });
        });
        self.gui
            .handle_platform_output(&self.window, out.platform_output.clone());
        if mode != self.mode || (scale - self.scale).abs() > 0.001 {
            self.mode = mode;
            self.scale = scale;
            self.gpu.set_upscale(scale, mode);
        }
        if interp != self.interp {
            match self.gpu.set_frame_interpolation(interp) {
                Ok(()) => {
                    self.interp = interp;
                    self.interp_err = None;
                }
                Err(e) => self.interp_err = Some(e),
            }
        }
        let frame = demo_frame(
            self.eye,
            forward,
            self.start.elapsed().as_secs_f32(),
            &self.cubes,
        );
        let t0 = Instant::now();
        self.last_stats = self.gpu.draw(&frame, &ctx, out, None)?;
        self.last_frame_ms = t0.elapsed().as_secs_f32() * 1000.0;
        Ok(())
    }
}
