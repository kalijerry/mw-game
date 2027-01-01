//! 画质与镜头控件读写设置值的映射。

use super::picture::{Group, Knob, Pic};
use crate::settings::picture::{DepthMode, LensStyle, QualityItem, QualityLevel};
use crate::settings::Settings;

/// 滑条范围：最小值、最大值、步长。分段控件返回 `None`。
pub(super) const fn range(k: Knob) -> Option<(f32, f32, f32)> {
    match k {
        Knob::Style | Knob::Quality | Knob::Depth => None,
        Knob::Exposure => Some((-3.0, 3.0, 0.25)),
        Knob::Glow | Knob::Blur => Some((0.0, 2.0, 0.1)),
        Knob::Vignette | Knob::Optics(_) => Some((0.0, 1.0, 0.05)),
        // 0 是自动对焦画面中间。
        Knob::Focus => Some((0.0, 128.0, 1.0)),
        Knob::Camera(c) => super::picture_camera::range(c),
        Knob::Clouds(l) => super::picture_clouds::range(l),
        Knob::Gi(l) => super::picture_gi::range(l),
        Knob::Grade(g) => g.range(),
        Knob::Look(l) => super::picture_look::range(l),
        Knob::Materials(l) => super::picture_materials::range(l),
        Knob::Tape(t) => super::picture_analog::range(t),
        Knob::OpticsLens(o) => super::picture_optics::range(o),
        Knob::Sky(k) => k.range(),
        Knob::Water(w) => super::picture_water::range(w),
    }
}

/// 滑条当前值。
pub(super) fn knob_value(k: Knob, s: &Settings) -> f32 {
    let mut lens = s.lens.clone();
    match k {
        Knob::Exposure => lens.exposure_compensation,
        Knob::Glow if !s.glow => 0.0,
        Knob::Glow => lens.glow_strength,
        Knob::Vignette => lens.vignette,
        Knob::Focus => lens.focus_distance.unwrap_or(0.0),
        Knob::Blur => lens.blur_amount,
        Knob::Optics(i) => *lens.strength_mut(i),
        Knob::Camera(c) => super::picture_camera::knob_value(c, s),
        Knob::Clouds(l) => super::picture_clouds::knob_value(l, s),
        Knob::Gi(l) => super::picture_gi::knob_value(l, s),
        Knob::Grade(g) => g.value(&s.look.grade),
        Knob::Look(l) => super::picture_look::knob_value(l, s),
        Knob::Materials(l) => super::picture_materials::knob_value(l, s),
        Knob::Tape(t) => super::picture_analog::knob_value(t, s),
        Knob::OpticsLens(o) => super::picture_optics::knob_value(o, s),
        Knob::Sky(k) => k.value(&s.sky),
        Knob::Water(w) => super::picture_water::knob_value(w, s),
        Knob::Style | Knob::Quality | Knob::Depth => 0.0,
    }
}

pub(super) fn set_knob(k: Knob, v: f32, s: &mut Settings) {
    let Some((lo, hi, step)) = range(k) else {
        return;
    };
    let v = ((v.clamp(lo, hi) / step).round() * step * 100.0).round() / 100.0;
    match k {
        Knob::Exposure => s.lens.exposure_compensation = v,
        Knob::Glow => s.set_glow_strength(v),
        Knob::Vignette => s.lens.vignette = v,
        Knob::Focus => s.lens.focus_distance = (v > 0.0).then_some(v),
        Knob::Blur => s.lens.blur_amount = v,
        Knob::Optics(i) => *s.lens.strength_mut(i) = v,
        Knob::Camera(c) => super::picture_camera::set_knob(c, v, s),
        Knob::Clouds(l) => super::picture_clouds::set_knob(l, v, s),
        Knob::Gi(l) => super::picture_gi::set_knob(l, v, s),
        Knob::Grade(g) => g.set(&mut s.look.grade, v as i16),
        Knob::Look(l) => super::picture_look::set_knob(l, v, s),
        Knob::Materials(l) => super::picture_materials::set_knob(l, v, s),
        Knob::Tape(t) => super::picture_analog::set_knob(t, v, s),
        Knob::OpticsLens(o) => super::picture_optics::set_knob(o, v, s),
        Knob::Sky(k) => k.set(v, &mut s.sky),
        Knob::Water(w) => super::picture_water::set_knob(w, v, s),
        Knob::Style | Knob::Quality | Knob::Depth => {}
    }
}

const LEVELS: [QualityLevel; 6] = [
    QualityLevel::Off,
    QualityLevel::Low,
    QualityLevel::Medium,
    QualityLevel::High,
    QualityLevel::Top,
    QualityLevel::Cinema,
];
const LEVEL_KEYS: [&str; 6] = [
    "picture.level.off",
    "picture.level.low",
    "picture.level.medium",
    "picture.level.high",
    "picture.level.top",
    "picture.level.cinema",
];
const STYLES: [LensStyle; 4] = [
    LensStyle::Clear,
    LensStyle::Soft,
    LensStyle::Cinematic,
    LensStyle::Custom,
];
const DEPTHS: [DepthMode; 3] = [DepthMode::Off, DepthMode::Background, DepthMode::Photo];

/// 分段控件的选项键和选中下标。
pub(super) fn choices(pic: Pic, s: &Settings) -> Option<(&'static [&'static str], usize)> {
    let at = |l: QualityLevel| LEVELS.iter().position(|x| *x == l).unwrap_or(0);
    match pic {
        Pic::Item(QualityItem::VoxelRange) => Some((
            &super::picture_range::LABELS,
            at(s.quality_level(QualityItem::VoxelRange)),
        )),
        Pic::Item(i) => Some((&LEVEL_KEYS, at(s.quality_level(i)))),
        // 镜头质量没有关。
        Pic::Knob(Knob::Quality) => {
            Some((&LEVEL_KEYS[1..], at(s.lens.lens_quality).saturating_sub(1)))
        }
        Pic::Knob(Knob::Style) => Some((
            &[
                "picture.style.clear",
                "picture.style.soft",
                "picture.style.cinematic",
                "picture.style.custom",
            ],
            STYLES
                .iter()
                .position(|x| *x == s.lens_style())
                .unwrap_or(3),
        )),
        Pic::Knob(Knob::Depth) => Some((
            &[
                "picture.depth.off",
                "picture.depth.background",
                "picture.depth.photo",
            ],
            if s.depth_blur {
                DEPTHS
                    .iter()
                    .position(|x| *x == s.lens.depth_of_field)
                    .unwrap_or(1)
            } else {
                0
            },
        )),
        Pic::Knob(Knob::Camera(c)) => super::picture_camera::choices(c, s),
        Pic::Knob(Knob::Clouds(l)) => super::picture_clouds::choices(l, s),
        Pic::Knob(Knob::Gi(l)) => super::picture_gi::choices(l, s),
        Pic::Knob(Knob::Grade(g)) => g.choices(&s.look.grade),
        Pic::Knob(Knob::Look(l)) => super::picture_look::choices(l, s),
        Pic::Knob(Knob::Materials(l)) => super::picture_materials::choices(l, s),
        Pic::Knob(Knob::Tape(t)) => super::picture_analog::choices(t, s),
        Pic::Knob(Knob::OpticsLens(o)) => super::picture_optics::choices(o, s),
        Pic::Knob(Knob::Sky(k)) => k.choices(&s.sky),
        Pic::Knob(Knob::Water(w)) => super::picture_water::choices(w, s),
        _ => None,
    }
}

pub(super) fn choose(pic: Pic, n: usize, s: &mut Settings) {
    match pic {
        Pic::Item(i) => s.set_quality(i, LEVELS[n.min(5)]),
        Pic::Knob(Knob::Quality) => s.lens.lens_quality = LEVELS[(n + 1).min(5)],
        Pic::Knob(Knob::Style) => s.set_lens_style(STYLES[n.min(3)]),
        Pic::Knob(Knob::Depth) => s.set_depth_mode(DEPTHS[n.min(2)]),
        Pic::Knob(Knob::Camera(c)) => super::picture_camera::choose(c, n, s),
        Pic::Knob(Knob::Clouds(l)) => super::picture_clouds::choose(l, n, s),
        Pic::Knob(Knob::Gi(l)) => super::picture_gi::choose(l, n, s),
        Pic::Knob(Knob::Grade(g)) => g.set(&mut s.look.grade, n as i16),
        Pic::Knob(Knob::Look(l)) => super::picture_look::choose(l, n, s),
        Pic::Knob(Knob::Materials(l)) => super::picture_materials::choose(l, n, s),
        Pic::Knob(Knob::Tape(t)) => super::picture_analog::set_knob(t, n as f32, s),
        Pic::Knob(Knob::OpticsLens(o)) => super::picture_optics::choose(o, n, s),
        Pic::Knob(Knob::Sky(k)) => k.choose(n, &mut s.sky),
        Pic::Knob(Knob::Water(w)) => super::picture_water::choose(w, n, s),
        _ => {}
    }
}

pub(super) fn reset(group: Group, s: &mut Settings) {
    let fresh = Settings::default();
    match group {
        Group::Surface => {
            s.reset_quality(&QualityItem::ALL[..4]);
            s.ground_cover = fresh.ground_cover;
            s.particles = fresh.particles;
        }
        Group::Light => s.reset_quality(&QualityItem::ALL[4..]),
        Group::Lens => {
            s.lens = fresh.lens;
            s.glow = fresh.glow;
            s.depth_blur = fresh.depth_blur;
        }
        Group::Camera => super::picture_camera::reset(s),
        Group::Clouds => super::picture_clouds::reset(s),
        Group::Gi => super::picture_gi::reset(s),
        Group::Grade => s.look.grade = Default::default(),
        Group::Look => super::picture_look::reset(s),
        Group::Materials => super::picture_materials::reset(s),
        Group::Tape => s.tape = fresh.tape,
        Group::Optics => super::picture_optics::reset(s),
        Group::Sky => s.sky = Default::default(),
        Group::Water => super::picture_water::reset(s),
    }
}
