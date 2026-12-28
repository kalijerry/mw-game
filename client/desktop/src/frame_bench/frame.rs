//! 从 `frame_bench` 拆出：`frame`、`run`。

use super::*;

pub fn run(dir: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (frames, rounds) = (
        number("MW_BENCH_FRAMES", 300).max(1),
        number("MW_BENCH_ROUNDS", 5).max(1),
    );
    let source = std::env::var_os("MW_BENCH_WORLD");
    let mut rig = Rig::open(compat, tier, source.as_ref().map(Path::new))?;
    rig.vui.ui.set_mode(Mode::Survival);
    rig.vui.ui.clear_inventory();
    for (item, count) in [
        ("stone", 64),
        ("plank", 40),
        ("iron_ingot", 12),
        ("coal", 8),
    ] {
        rig.vui.ui.give(item, count)?;
    }
    let mut text = report::header(&rig.gpu, (rig.size, rig.ratio), rig.eye, frames, rounds);
    for (name, motion, panel) in CASES {
        rig.set_panel(panel);
        let case = (motion, panel);
        let mut all = Vec::with_capacity(rounds);
        for _ in 0..rounds {
            // 每轮先走十帧，让界面排好版、缓冲涨到位。
            for i in 0..10 {
                rig.frame(case, i, None, None)?;
            }
            let mut samples = Samples::default();
            for i in 0..frames {
                rig.frame(case, i, None, Some(&mut samples))?;
            }
            all.push(samples);
        }
        text += &report::rows(name, rig.gpu.voxel_stats(), &all, motion == Motion::Edit);
        for i in [0, frames / 2, frames - 1] {
            rig.frame(case, i.saturating_sub(1), None, None)?;
            let file = dir.join(format!("{name}-{i}.png"));
            rig.frame(case, i, Some(&file), None)?;
        }
    }
    std::fs::write(dir.join("frame-bench.md"), &text).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

impl Rig {
    /// 画一帧；`file` 有值时另存成图，不计入样本。
    pub(super) fn frame(
        &mut self,
        case: (Motion, Panel),
        i: usize,
        file: Option<&Path>,
        samples: Option<&mut Samples>,
    ) -> Result<(), String> {
        let (motion, panel) = case;
        let t = i as f32;
        let yaw = match motion {
            Motion::Still | Motion::Edit => 0.,
            Motion::Turn => t * 0.5f32.to_radians(),
            Motion::Walk => t * 0.05f32.to_radians(),
        };
        let forward = Mat3::from_rotation_y(-yaw) * Vec3::new(0., -0.12, -1.).normalize();
        let walked = if motion == Motion::Walk { t * 0.1 } else { 0. };
        let eye = self.eye + Vec3::new(0.3, 0., -1.) * walked;
        let mut upload = None;
        if motion == Motion::Edit && !self.near.is_empty() {
            let n = i % self.near.len();
            self.near[n].revision += 1 << 32;
            if let Some((voxels, device)) = self.gpu.voxels() {
                // 只量重传调用，预热帧和截图帧都不采样。
                let start = samples.is_some().then(Instant::now);
                voxels.upload(device, &self.near[n..=n]);
                upload = start.map(|t| t.elapsed());
            }
        }
        let perf = ("Immediate", 4.2, None);
        let immersion = view::Immersion::at(&self.world.game, eye.as_dvec3());
        immersion.apply(&mut self.gpu);
        let mut hud = crate::voxel_app::hud_info(
            &self.world.game,
            &self.vui.ui,
            None,
            perf,
            immersion.in_lava,
        );
        if matches!(panel, Panel::Moving | Panel::Debug) {
            (hud.pos, hud.yaw) = (eye.as_dvec3(), yaw);
        }
        // 累计建网格次数随加载快慢变，固定住才能逐像素对比。
        hud.meshes = 0;
        hud.fps_line = Some(format!("{:.0} FPS", hud.fps));
        hud.fps = 240.;
        hud.prompt_hint = Some("E 背包  ·  Esc 菜单".into());
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::from(self.size),
            )),
            time: Some(f64::from(t) / 60.),
            ..Default::default()
        };
        let viewport = raw.viewports.entry(raw.viewport_id).or_default();
        viewport.native_pixels_per_point = Some(self.ratio);
        let frame = Frame {
            eye: eye.into(),
            forward,
            up: Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: (self.world.game.view_distance() as f32 * 16. * 1.5).max(220.),
        };
        let overlay = &self.overlay;
        let t0 = Instant::now();
        let full = self.vui.run(&mut self.world.game, &self.ctx, raw, &|c| {
            overlay.draw(c, &hud)
        });
        let layout = t0.elapsed();
        self.gpu.draw(&frame, &self.ctx, full, file)?;
        let times = self.gpu.draw_times();
        self.gpu.wait_idle()?;
        if let Some(samples) = samples {
            samples.push(layout, times, upload);
            samples.push_wall(t0.elapsed());
        }
        Ok(())
    }
}
