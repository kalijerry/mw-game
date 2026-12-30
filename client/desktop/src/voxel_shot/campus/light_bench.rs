//! 面板厂离屏采样。每个变体先走同样的预热和相机序列，再单独重走一遍出图。

mod args;
mod scene;
mod station;

use super::views;
use args::Plan;
use mw_graphics::voxel::diagnostic_light::LightDiagnostic;
use mw_graphics::{BackendPreference, Renderer, UpscaleMethod};
use mw_scene::scene::Cube;
use serde_json::{json, Value};
use station::{Station, CHUNKS};
use std::{ffi::OsString, fs, path::Path, time::Instant};

type Variant = (&'static str, Option<LightDiagnostic>);

const VARIANTS: [Variant; 6] = [
    ("baseline", None),
    (
        "no_near_soft_shadows",
        Some(LightDiagnostic::NearSoftShadows),
    ),
    ("no_extra_lamps", Some(LightDiagnostic::ExtraLamps)),
    ("no_contact_ao", Some(LightDiagnostic::ContactAo)),
    (
        "no_screen_reflections",
        Some(LightDiagnostic::ScreenReflections),
    ),
    (
        "no_voxel_reflections",
        Some(LightDiagnostic::VoxelReflections),
    ),
];

pub(crate) fn run(args: &[OsString], preference: BackendPreference) -> Result<(), String> {
    let plan = Plan::parse(args)?;
    let list = views(&plan.campus, CHUNKS)?;
    let stations = plan
        .stations
        .iter()
        .map(|key| {
            let view_key = if key == "walk" { "steppers" } else { key };
            let mut found = list.iter().filter(|(name, _)| name == view_key);
            let at = found
                .next()
                .ok_or_else(|| format!("存档缺少机位 {view_key}"))?;
            if found.next().is_some() {
                return Err(format!("存档含有重复机位 {view_key}"));
            }
            let mut at = at.1;
            at.hours = 12.;
            Ok(Station {
                key: key.clone(),
                at,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let report = plan.out.join("gpu-light-bench.json");
    if report.exists() {
        return Err(format!(
            "报告已存在，请使用新的输出目录：{}",
            report.display()
        ));
    }
    fs::create_dir_all(&plan.out).map_err(|e| format!("建输出目录失败：{e}"))?;
    let mut gpu = Renderer::offscreen_with_preference(plan.size, plan.compat, preference)?;
    let hardware = gpu.gpu_report().clone();
    let expected = match preference {
        BackendPreference::Auto => None,
        BackendPreference::Dx12 => Some("dx12"),
        BackendPreference::Vulkan => Some("vulkan"),
    };
    if !plan.compat && expected.is_some_and(|api| api != hardware.backend) {
        return Err(format!(
            "指定的图形接口不可用，当前接口为 {}",
            hardware.backend
        ));
    }
    gpu.keep_offscreen_target();
    let mut series = Vec::new();
    for station in &stations {
        let station_series =
            measure(&mut gpu, &plan, station).map_err(|e| format!("{}：{e}", station.key))?;
        series.extend(station_series);
    }
    let data = json!({
        "schema": "mw-game/gpu-light-bench/v1",
        "build": crate::build_tag(), "adapter": hardware.name, "backend": hardware.backend,
        "driver": hardware.driver, "driver_info": hardware.driver_info,
        "size": plan.size, "render_size": gpu.render_size().0, "scale": plan.scale,
        "tier": "top", "framegen": false, "glow": false, "compat": plan.compat,
        "upscale": gpu.upscaling().then_some("general"),
        "tile_size_requested": crate::voxel_pack::chosen_size(),
        "warmup": plan.warmup, "samples": plan.samples, "rounds": plan.rounds,
        "stations": stations.iter().map(|station| (&station.key, station.metadata()))
            .collect::<std::collections::BTreeMap<_, _>>(),
        "series": series,
    });
    let bytes = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
    fs::write(&report, bytes).map_err(|e| format!("写入 {} 失败：{e}", report.display()))?;
    eprintln!("打光基准 → {}", report.display());
    Ok(())
}

fn measure(gpu: &mut Renderer, plan: &Plan, station: &Station) -> Result<Vec<Value>, String> {
    let cubes = scene::open(gpu, plan, station)?;
    let dir = plan.out.join(&station.key);
    fs::create_dir_all(&dir).map_err(|e| format!("建机位目录失败：{e}"))?;
    let mut bench = Bench {
        gpu,
        plan,
        station,
        cubes: &cubes,
        ui: egui::Context::default(),
    };
    // 让目标格式和超分管线就位。后续只编译打光的变体，沿用其余管线。
    bench.draw(0, None)?;
    bench.check(None)?;
    let mut records: [Vec<Value>; VARIANTS.len()] = std::array::from_fn(|_| Vec::new());
    let mut memory = [None; VARIANTS.len()];
    for round in 0..plan.rounds {
        for offset in 0..VARIANTS.len() {
            let which = (offset + round as usize) % VARIANTS.len();
            let variant = VARIANTS[which];
            bench.warm(variant)?;
            memory[which] = memory[which].max(bench.gpu.gpu_memory().map(|m| m.used));
            for index in 0..plan.samples {
                let cpu_ms = bench.draw(index as i32, None)?;
                bench.check(variant.1)?;
                records[which].push(bench.sample(round, index, cpu_ms)?);
            }
            let used = bench.gpu.gpu_memory().map(|m| m.used);
            memory[which] = memory[which].max(used);
            eprintln!(
                "{} {}，第 {}/{} 遍",
                station.key,
                variant.0,
                round + 1,
                plan.rounds
            );
        }
    }
    let kept = station.shot_frames(plan.samples);
    VARIANTS
        .into_iter()
        .zip(records)
        .zip(memory)
        .map(|((variant, frames), memory_bytes)| {
            bench.warm(variant)?;
            for index in 0..=*kept.last().unwrap_or(&0) {
                let shot = kept.contains(&index).then(|| dir.join(format!("{}-{index:03}.png", variant.0)));
                bench.draw(index as i32, shot.as_deref())?;
                bench.check(variant.1)?;
            }
            Ok(json!({"station": station.key, "variant": variant.0, "frames": frames, "memory_bytes": memory_bytes}))
        })
        .collect()
}

struct Bench<'a> {
    gpu: &'a mut Renderer,
    plan: &'a Plan,
    station: &'a Station,
    cubes: &'a [Cube],
    ui: egui::Context,
}

impl Bench<'_> {
    fn draw(&mut self, index: i32, shot: Option<&Path>) -> Result<f32, String> {
        let frame = self.station.frame(index, self.cubes);
        let [width, height] = self.plan.size;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width as f32, height as f32),
            )),
            ..Default::default()
        };
        let full = self.ui.run_ui(raw, |_| {});
        let _ = self.gpu.take_gpu_timings();
        let start = Instant::now();
        self.gpu.draw(&frame, &self.ui, full, shot)?;
        let cpu_ms = start.elapsed().as_secs_f32() * 1000.;
        self.gpu.wait_idle()?;
        Ok(cpu_ms)
    }

    fn warm(&mut self, variant: Variant) -> Result<(), String> {
        self.gpu
            .set_light_diagnostic(variant.1)
            .map_err(|e| format!("{}：{e}", variant.0))?;
        for i in -(self.plan.warmup as i32)..0 {
            self.draw(i, None)?;
            self.check(variant.1)?;
        }
        Ok(())
    }

    fn check(&self, variant: Option<LightDiagnostic>) -> Result<(), String> {
        let (size, why) = self.gpu.render_size();
        let wants = (self.plan.scale < 1.).then_some(UpscaleMethod::General);
        let wanted_size = self
            .plan
            .size
            .map(|v| ((v as f32 * self.plan.scale).round() as u32).clamp(v.min(2), v));
        if size != wanted_size || wants != self.gpu.upscale_method() || why.is_some() {
            return Err(format!(
                "画质回退，当前绘制尺寸 {size:?}：{}",
                why.unwrap_or("超分检查失败")
            ));
        }
        if variant.is_some() && !self.gpu.light_diagnostic_ready() {
            return Err("打光诊断管线与当前绘制格式不匹配".into());
        }
        Ok(())
    }

    fn sample(&mut self, round: u32, frame: u32, cpu_ms: f32) -> Result<Value, String> {
        let (gpu_ms, passes) = self
            .gpu
            .take_gpu_timings()
            .ok_or("没有读到本帧 GPU 时间戳")?;
        let mut timing = std::collections::BTreeMap::new();
        for pass in passes {
            timing.insert(pass.name, pass.ms);
        }
        let light_ms = *timing
            .get("light")
            .filter(|ms| ms.is_finite() && **ms > 0.)
            .ok_or("没有有效的主视图打光分段时间戳")?;
        if !gpu_ms.is_finite() || gpu_ms < light_ms {
            return Err("整帧 GPU 时间戳无效".into());
        }
        if !timing.contains_key(mw_radiance::ID) || !timing.contains_key(mw_horizon::ID) {
            return Err("最高档的全局光照或远景通道未启用".into());
        }
        Ok(
            json!({ "gpu_ms": gpu_ms, "light_ms": light_ms, "cpu_ms": cpu_ms,
            "passes_ms": timing, "round": round, "frame": frame }),
        )
    }
}
