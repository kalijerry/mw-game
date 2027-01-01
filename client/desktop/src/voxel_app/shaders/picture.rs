//! 画质单项覆盖和镜头偏好交给渲染器。没改过任何项时，画面和只选整档完全一样。

use mw_graphics::voxel::pack::Tier;
use mw_graphics::{camera_opt, caps, lens, optics, optics::Optics, DepthBlur, Renderer};
use mw_ui::settings::picture::{
    preset_level, CameraPrefs, DepthMode, ExposureMode, FisheyeCrop, FisheyeKind, HdrMode,
    LensCoating, LookPrefs, MeterMode, OpticalLensPrefs, QualityItem, QualityLevel, ShownLens,
    ShutterMode, WarpRecon,
};
use mw_ui::settings::Settings;

mod clouds;
mod tape;

fn item(item: QualityItem) -> caps::Item {
    use caps::Item as To;
    use QualityItem as From;
    match item {
        From::Shadows => To::Shadows,
        From::CloudsFog => To::CloudsFog,
        From::Water => To::Water,
        From::MaterialDetail => To::MaterialDetail,
        From::VoxelRange => To::VoxelRange,
        From::VoxelReflection => To::VoxelReflection,
        From::LampShadows => To::LampShadows,
        From::IndirectLight => To::IndirectLight,
        From::HandLight => To::HandLight,
        From::ActorShadows => To::ActorShadows,
    }
}

fn level(level: QualityLevel) -> caps::Level {
    match level {
        QualityLevel::Off => caps::Level::Off,
        QualityLevel::Low => caps::Level::Low,
        QualityLevel::Medium => caps::Level::Medium,
        QualityLevel::High => caps::Level::High,
        QualityLevel::Top => caps::Level::Top,
        QualityLevel::Cinema => caps::Level::Cinema,
    }
}

fn camera(c: &CameraPrefs) -> camera_opt::CameraExposure {
    camera_opt::CameraExposure {
        mode: match c.exposure_mode {
            ExposureMode::Auto => camera_opt::ExposureMode::Auto,
            ExposureMode::Manual => camera_opt::ExposureMode::Manual,
            ExposureMode::Program => camera_opt::ExposureMode::Program,
            ExposureMode::Aperture => camera_opt::ExposureMode::Aperture,
            ExposureMode::Shutter => camera_opt::ExposureMode::Shutter,
        },
        aperture: c.aperture,
        shutter: c.shutter,
        iso: c.iso,
        auto_iso: c.auto_iso,
        auto_iso_max: c.auto_iso_max,
        min_shutter: c.min_shutter,
        meter: match c.meter_mode {
            MeterMode::Evaluative => camera_opt::MeterMode::Evaluative,
            MeterMode::Average => camera_opt::MeterMode::Average,
            MeterMode::CenterWeighted => camera_opt::MeterMode::CenterWeighted,
            MeterMode::Partial => camera_opt::MeterMode::Partial,
            MeterMode::Spot => camera_opt::MeterMode::Spot,
            MeterMode::HighlightWeighted => camera_opt::MeterMode::HighlightWeighted,
        },
        histogram: c.histogram_metering,
        nd_stops: c.nd_stops,
        cpl_enabled: c.cpl_enabled,
        cpl_angle_deg: c.cpl_angle_deg,
    }
    .clamped()
}

fn optical_lens(o: &OpticalLensPrefs) -> optics::OpticalLens {
    use optics::lenses as g;
    g::OpticalLens {
        enabled: o.enabled,
        preset_id: o.preset_id,
        design: g::OpticalDesign::from_index(o.design.index() as u8),
        coating: match o.coating {
            LensCoating::Uncoated => g::LensCoating::Uncoated,
            LensCoating::SingleWarm => g::LensCoating::SingleWarm,
            LensCoating::MultiNeutral => g::LensCoating::MultiNeutral,
            LensCoating::CinemaCyan => g::LensCoating::CinemaCyan,
            LensCoating::FluoriteLowCa => g::LensCoating::FluoriteLowCa,
        },
        blades: o.blades,
        distortion_strength: o.distortion_strength,
        distortion_k1: o.distortion_k1,
        distortion_k2: o.distortion_k2,
        mustache_k3: o.mustache_k3,
        lateral_ca: o.lateral_ca,
        fisheye: match o.fisheye {
            FisheyeKind::None => g::FisheyeKind::None,
            FisheyeKind::Equidistant => g::FisheyeKind::Equidistant,
            FisheyeKind::Orthographic => g::FisheyeKind::Orthographic,
        },
        fisheye_crop: match o.fisheye_crop {
            FisheyeCrop::FillCorners => g::FisheyeCrop::FillCorners,
            FisheyeCrop::MatchWidth => g::FisheyeCrop::MatchWidth,
        },
        recon: match o.recon {
            WarpRecon::Auto => g::WarpRecon::Auto,
            WarpRecon::FinalStretch => g::WarpRecon::FinalStretch,
            WarpRecon::TaaJitter => g::WarpRecon::TaaJitter,
        },
    }
    .clamped()
}

fn look_settings(l: &LookPrefs) -> lens::LookSettings {
    lens::LookSettings {
        grade: lens::GradeSettings {
            enabled: l.grade.enabled,
            basic: l.grade.basic,
            zones: l.grade.zones,
            hsl: l.grade.hsl,
            levels: l.grade.levels,
            curve: l.grade.curve,
            split: l.grade.split,
            cdl: l.grade.cdl,
            saturation: l.grade.saturation,
        },
        preset: lens::LookPresetId::from_index(l.preset.index()),
        strength: l.strength,
        custom: lens::LookParams {
            contrast: l.custom.contrast,
            saturation: l.custom.saturation,
            vibrance: l.custom.vibrance,
            temperature: l.custom.temperature,
            tint: l.custom.tint,
            shoulder: l.custom.shoulder,
            shadow_lift: l.custom.shadow_lift,
            split_warmth: l.custom.split_warmth,
            bleach: l.custom.bleach,
        },
        purkinje: l.purkinje,
        bloomy_fog: l.bloomy_fog,
        hdr_mode: match l.hdr_mode {
            HdrMode::Sdr => lens::HdrMode::Sdr,
            HdrMode::Hdr400 => lens::HdrMode::Hdr400,
            HdrMode::Hdr1000 => lens::HdrMode::Hdr1000,
        },
        cas_sharpness: l.cas_sharpness,
        film_grain: l.film_grain,
        lut_strength: l.lut_strength,
    }
    .clamped()
}

fn sync_cube_lut(gpu: &mut Renderer, path: &str) {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        gpu.set_cube_lut(None);
        let _ = gpu.set_photo_histogram(false);
        return;
    }
    let loaded = std::fs::metadata(trimmed)
        .map_err(|e| format!("无法读取 LUT 文件 {trimmed}：{e}"))
        .and_then(|meta| {
            let max = lens::MAX_LUT_BYTES as u64;
            if meta.len() > max {
                Err(format!("LUT 文件过大：{} 字节（上限 {max}）", meta.len()))
            } else {
                std::fs::read_to_string(trimmed).map_err(|e| format!("读取 LUT 文本失败：{e}"))
            }
        });
    match loaded {
        Ok(text) => {
            if let Err(err) = gpu.load_cube_lut_from_str(&text) {
                eprintln!("3D LUT 校验失败，已回退为单位表：{err}");
            }
        }
        Err(err) => {
            gpu.set_cube_lut(None);
            let _ = gpu.set_photo_histogram(false);
            eprintln!("3D LUT 加载失败，已回退为单位表：{err}");
        }
    }
}

/// 玩家单独改过的项套在 `tier` 的预设上。没改过，或档位由启动参数临时指定时为 `None`。
fn request(settings: &Settings, tier: Tier, forced: bool) -> Option<caps::Request> {
    let own = QualityItem::ALL
        .into_iter()
        .filter(|&i| !forced && settings.quality_level(i) != preset_level(settings.shaders, i));
    own.fold(None, |made, i| {
        let base = made.unwrap_or_else(|| caps::Request::preset(tier));
        Some(base.with(item(i), level(settings.quality_level(i))))
    })
}

/// 要渲染的镜头值。原有的光晕和景深开关在默认样式下走原来的画法，
/// 这里给中性值；`film` 是基础档以上的画法，原有景深只在它们上面生效。
fn lens_settings(
    shown: &ShownLens,
    cam: &CameraPrefs,
    opt: &OpticalLensPrefs,
    look: &LookPrefs,
    film: bool,
) -> lens::LensSettings {
    let p = &shown.prefs;
    let glow = shown.glow_strength;
    let plain = shown.depth_of_field == DepthMode::Background
        && p.focus_distance.is_none()
        && p.blur_amount == 1.;
    let depth_of_field = match shown.depth_of_field {
        DepthMode::Off => DepthBlur::Off,
        _ if plain && !film => DepthBlur::Off,
        DepthMode::Background => DepthBlur::Background,
        DepthMode::Photo => DepthBlur::Photo,
    };
    lens::LensSettings {
        shutter: match cam.integration {
            ShutterMode::Off => lens::Shutter::Off,
            ShutterMode::Motion => lens::Shutter::Motion,
            ShutterMode::Long => lens::Shutter::Long,
        },
        basic: lens::Basic {
            metering: lens::Metering::Auto,
            exposure: p.exposure_compensation,
            glow: if glow == 1. { 0. } else { glow },
            depth_of_field,
            focus_distance: p.focus_distance,
            blur_amount: p.blur_amount,
            vignette: p.vignette,
            camera: camera(cam),
        },
        optics: Optics {
            flare: p.flare,
            ghosts: p.ghosts,
            light_spots: p.light_spots,
            starburst: p.starburst,
            halo: p.halo,
            dirt: p.dirt,
            haze_glare: p.haze_glare,
            point_spread: p.point_spread,
        },
        optical: optical_lens(opt),
        bokeh: lens::Bokeh {
            roundness: opt.roundness,
            rim: opt.rim,
            axial: opt.axial,
        },
        look: look_settings(look),
        quality: level(p.lens_quality),
    }
}

/// 换档之前记下请求，新档的着色器一次编好，见 [`crate::voxel_view::set_shaders`]。
pub(super) fn stage(gpu: &mut Renderer, settings: &Settings, tier: Tier, forced: bool) {
    gpu.set_quality_request(request(settings, tier, forced));
}

/// 同步画质和镜头，撤销和重置共用，未更改时不重编管线。
pub(super) fn sync(gpu: &mut Renderer, settings: &Settings, forced: bool) -> Result<bool, String> {
    let voxels = gpu.voxels().map(|(v, _)| (v.tier(), v.smoothed()));
    let (tier, film) = voxels.unwrap_or((Tier::Baseline, false));
    sky::apply(gpu, settings.shown_sky());
    stage(gpu, settings, tier, forced);
    materials::sync(gpu, (!forced).then_some(settings.materials));
    gpu.set_photo_histogram(settings.camera.photo_histogram)?;
    let mut camera = settings.camera.clone();
    camera.integration = settings.shown_shutter();
    sync_cube_lut(gpu, &settings.look.lut_path);
    clouds::sync(gpu, settings.clouds);
    tape::sync(gpu, settings);
    gpu.set_lens_settings(lens_settings(
        &settings.shown_lens(),
        &camera,
        &settings.shown_optics(),
        &settings.look,
        film,
    ));
    if let Some((v, _)) = gpu.voxels() {
        v.set_water_profiles(settings.water.profiles, settings.water.parallax);
    }
    gpu.apply_scene_quality()
}

pub(super) fn clear(gpu: &mut Renderer) {
    gpu.set_quality_request(None);
    materials::sync(gpu, None);
    gpu.set_cube_lut(None);
    let _ = gpu.set_photo_histogram(false);
    sky::apply(gpu, Default::default());
    gpu.set_tape(Default::default());
    gpu.set_lens_settings(Default::default());
}

#[cfg(test)]
mod camera_tests;
#[cfg(test)]
mod cinema_tests;
#[cfg(test)]
mod look_tests;
mod materials;
#[cfg(test)]
mod optics_tests;
mod sky;
#[cfg(test)]
mod tests;
