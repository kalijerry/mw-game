//! 固定机位的河岸示意图，只使用设置页的绘制命令。

use crate::draw::{Color, Corners, DrawList, GradientDir, Rect};
use crate::settings::picture::{QualityItem, QualityLevel};
use crate::settings::{Field, GroundCover, ParticleDensity, Settings, ShaderTier};

#[derive(Clone, Copy)]
pub(super) struct Scene {
    tier: ShaderTier,
    glow: bool,
    bounce: bool,
    fog: bool,
    blur: bool,
    cover: GroundCover,
    particles: ParticleDensity,
}

impl Scene {
    pub(super) const REFERENCE: Self = Self {
        tier: ShaderTier::Basic,
        glow: false,
        bounce: false,
        fog: false,
        blur: false,
        cover: GroundCover::Off,
        particles: ParticleDensity::Off,
    };

    pub(super) fn selected(s: &Settings) -> Self {
        Self {
            tier: s.shaders,
            glow: s.glow && s.shaders.needs_smoothing(),
            bounce: s.quality_level(QualityItem::IndirectLight) != QualityLevel::Off,
            fog: s.improved_fog,
            blur: matches!(s.shaders, ShaderTier::Top | ShaderTier::Cinema) && s.shows_depth_blur(),
            cover: s.shown_cover(),
            particles: s.particles,
        }
    }

    pub(super) fn effect_key(self, field: Field) -> Option<&'static str> {
        let toggle_key = |enabled| {
            if enabled {
                "settings.val.on"
            } else {
                "settings.val.off"
            }
        };
        Some(match field {
            Field::Glow => toggle_key(self.glow),
            Field::GlobalLight => toggle_key(self.bounce),
            Field::ImprovedFog => toggle_key(self.fog),
            Field::DepthBlur => toggle_key(self.blur),
            Field::GroundCover => self.cover.label_key(),
            Field::Particles => self.particles.label_key(),
            _ => return None,
        })
    }
}

pub(super) fn draw_scene(out: &mut DrawList, rect: Rect, scene: Scene) {
    let point = |x, y| [rect.x + rect.w * x, rect.y + rect.h * y];
    let area = |x, y, w, h| {
        let [x, y] = point(x, y);
        Rect::new(x, y, rect.w * w, rect.h * h)
    };
    let fill = |out: &mut DrawList, rect, color| {
        out.fill_rounded(rect, Corners::ZERO, Color::rgb(color));
    };
    let disk = |out: &mut DrawList, x, y, radius, color| {
        out.sector(
            point(x, y),
            0.0,
            rect.h * radius,
            0.0,
            std::f32::consts::TAU,
            color,
        );
    };
    let layered = scene.tier.needs_smoothing();
    let horizon = 0.56;
    out.with_clip(rect, |out| {
        if layered {
            out.gradient(
                area(0., 0., 1., horizon),
                Corners::ZERO,
                GradientDir::Vertical,
                Color::rgb(0x234b70),
                Color::rgb(0x9eb2b7),
            );
            for (x, y, w) in [(0.12, 0.18, 0.25), (0.19, 0.13, 0.15), (0.67, 0.24, 0.17)] {
                out.fill_rounded(
                    area(x, y, w, 0.035),
                    Corners::ZERO,
                    Color::rgba(223, 232, 237, 90),
                );
            }
        } else {
            fill(out, area(0., 0., 1., horizon), 0x607b92);
        }
        disk(out, 0.79, 0.16, 0.065, Color::rgb(0xf5dba6));

        for (x, y, w) in [(0.0, 0.43, 0.26), (0.18, 0.38, 0.21), (0.40, 0.47, 0.20)] {
            let color = if scene.blur { 0x708895 } else { 0x5a7889 };
            fill(out, area(x, y, w, horizon - y), color);
        }
        if scene.fog || scene.blur {
            out.gradient(
                area(0., 0.32, 1., horizon - 0.32),
                Corners::ZERO,
                GradientDir::Vertical,
                Color::rgba(164, 188, 200, 0),
                Color::rgba(164, 188, 200, 190),
            );
        }

        out.gradient(
            area(0., horizon, 1., 1. - horizon),
            Corners::ZERO,
            GradientDir::Vertical,
            Color::rgb(if layered { 0x507d94 } else { 0x45667b }),
            Color::rgb(0x233f55),
        );
        let reflections = match scene.tier {
            ShaderTier::Basic => 0,
            ShaderTier::Low => 2,
            ShaderTier::Medium => 4,
            ShaderTier::High => 6,
            ShaderTier::Top | ShaderTier::Cinema => 9,
        };
        for i in 0..reflections {
            let i = i as f32;
            let y = 0.60 + i * 0.037;
            let x = 0.71 - i * 0.012;
            let w = 0.14 + i * 0.009;
            out.fill_rounded(
                area(x, y, w, 0.017),
                Corners::ZERO,
                Color::rgba(230, 208, 170, if i < 2. { 120 } else { 70 }),
            );
        }
        if matches!(
            scene.tier,
            ShaderTier::Medium | ShaderTier::High | ShaderTier::Top | ShaderTier::Cinema
        ) {
            out.gradient(
                area(0.17, 0.63, 0.23, 0.23),
                Corners::ZERO,
                GradientDir::Vertical,
                Color::rgba(35, 43, 44, 150),
                Color::rgba(35, 43, 44, 0),
            );
        }

        fill(out, area(0., 0.57, 0.49, 0.11), 0x425849);
        fill(out, area(0., 0.68, 0.42, 0.09), 0x344950);
        fill(out, area(0., 0.77, 0.32, 0.23), 0x273c46);

        fill(out, area(0.15, 0.37, 0.26, 0.20), 0x5f625a);
        fill(out, area(0.34, 0.37, 0.07, 0.20), 0x404b4a);
        fill(out, area(0.13, 0.34, 0.30, 0.045), 0x384f55);
        fill(out, area(0.17, 0.31, 0.22, 0.03), 0x4d666b);
        if scene.bounce {
            out.gradient(
                area(0.15, 0.48, 0.19, 0.09),
                Corners::ZERO,
                GradientDir::Vertical,
                Color::rgba(233, 140, 61, 120),
                Color::rgba(233, 140, 61, 0),
            );
        }
        if scene.glow {
            disk(out, 0.26, 0.445, 0.15, Color::rgba(255, 185, 82, 42));
            disk(out, 0.26, 0.445, 0.10, Color::rgba(255, 199, 104, 58));
        }
        fill(out, area(0.23, 0.41, 0.06, 0.07), 0xf9bf67);

        let grass = match scene.cover {
            GroundCover::Off => 0,
            GroundCover::Sparse => 3,
            GroundCover::Standard => 7,
            GroundCover::Lush => 12,
        };
        for i in 0..grass {
            let x = 0.018 + (i % 6) as f32 * 0.046;
            let y = 0.87 + (i / 6) as f32 * 0.086 + (i % 2) as f32 * 0.017;
            out.polyline(
                vec![
                    point(x, y),
                    point(x + 0.01, y - 0.05),
                    point(x + 0.021, y - 0.025),
                ],
                Color::rgb(0x8ca86b),
                1.0,
                false,
            );
        }
        let particles = match scene.particles {
            ParticleDensity::Off => 0,
            ParticleDensity::Reduced => 2,
            ParticleDensity::All => 6,
        };
        for (x, y) in [
            (0.45, 0.34),
            (0.49, 0.30),
            (0.44, 0.22),
            (0.54, 0.39),
            (0.47, 0.44),
            (0.58, 0.27),
        ]
        .into_iter()
        .take(particles)
        {
            disk(out, x, y, 0.012, Color::rgb(0xf1c87c));
        }
    });
}
