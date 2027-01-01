//! 物理大气：尘的浓度随天气变化，颜色全部由散射算出。分子和臭氧沿用上一层的常量。
//! 尘的消光与它的倍数 `k` 成正比，所以透射率拆成“分子和臭氧的透射率”和“`k` 为 1 时尘的光学厚度”
//! 两张表，读出来再合成；高次散射按两个 `k` 各烘一张，中间线性插值。
//! `graphics` 里的 `panorama_physical.wgsl` 是同一套公式。
use super::{
    clear_u, exp, rayleigh_phase, sample, sphere, to_ground, to_top, Body, CLEAR_SIZE, GROUND,
    RAYLEIGH, SOIL, SPREAD_SIZE, TOP,
};
use crate::voxel::mist::Mist;
use crate::voxel::sky::SkyState;
use glam::Vec3;
use std::f32::consts::PI;
use std::sync::OnceLock;

/// `k` 为 1 时地面每千米的尘散射。
pub const DUST_SCATTER: Vec3 = Vec3::new(12.5e-3, 29e-3, 41e-3);
/// 尘挡掉的光里散射出去的几成，其余被吸收；蓝光吸得多，尘多的傍晚才是橙红的。
pub const DUST_ALBEDO: Vec3 = Vec3::new(0.97, 0.75, 0.68);
/// 尘每往上这么多千米，浓度降到 1/e。
pub const DUST_HEIGHT: f32 = 1.2;
/// 两张高次散射表各按这个 `k` 烘。
pub const SPREAD_DUST: [f32; 2] = [0.3, 3.4];
/// 尘的相函数两瓣各向前多少。
pub const DUST_LOBES: [f32; 2] = [0.76, 0.30];
/// 窄的那一瓣占几成。
pub const NARROW_SHARE: f32 = 0.6;

/// 这一刻尘的倍数 `k`：随天气连续变，尘最重的日子涨得更快，太阳才会发红；清晨更浓。
pub fn dust_amount(sky: &SkyState) -> f32 {
    let dust = Mist::dust(sky);
    0.32 + (1.7 + 1.5 * dust * dust) * dust + 0.15 * Mist::morning(sky)
}

/// 尘的相函数，整个球面上积分为 1。
pub fn dust_phase(c: f32) -> f32 {
    let lobe = |g: f32| (1. - g * g) / (4. * PI * (1. + g * g - 2. * g * c).max(1e-4).powf(1.5));
    NARROW_SHARE * lobe(DUST_LOBES[0]) + (1. - NARROW_SHARE) * lobe(DUST_LOBES[1])
}

/// 高度 `h` 处分子散射、尘的浓度（相对地面）和臭氧吸收。
fn air(h: f32) -> (Vec3, f32, Vec3) {
    let thin = RAYLEIGH * (-h / 8.).exp();
    let dust = (-h / DUST_HEIGHT).exp();
    let ozone = super::OZONE * (1. - (h - 25.).abs() / 15.).max(0.);
    (thin, dust, ozone)
}

/// 预先算好的四张表。
pub struct PhysicalAir {
    /// 只算分子和臭氧时还剩多少光。
    pub molecules: Vec<Vec3>,
    /// `k` 为 1 时尘的光学厚度。
    pub dust: Vec<Vec3>,
    /// [`SPREAD_DUST`] 两个浓度下高次散射的亮度，除以天体的亮度。
    pub spread: [Vec<Vec3>; 2],
}

impl PhysicalAir {
    /// 全程序共用一份，第一次用时算。
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<PhysicalAir> = OnceLock::new();
        SHARED.get_or_init(Self::bake)
    }

    fn bake() -> Self {
        let [w, h] = CLEAR_SIZE;
        let mut made = Self {
            molecules: Vec::with_capacity(w * h),
            dust: Vec::with_capacity(w * h),
            spread: [Vec::new(), Vec::new()],
        };
        for j in 0..h {
            let r = GROUND + (TOP - GROUND) * (j as f32 / (h - 1) as f32).powi(2);
            let horizon = -(1. - (GROUND / r).powi(2)).max(0.).sqrt();
            for i in 0..w {
                let u = i as f32 / (w - 1) as f32;
                let mu = horizon + (1. - horizon) * u * u;
                let step = to_top(r, mu) / 64.;
                let (mut thin_depth, mut dust_depth) = (Vec3::ZERO, Vec3::ZERO);
                for k in 0..64 {
                    let t = (k as f32 + 0.5) * step;
                    let at = (r * r + t * t + 2. * r * mu * t).sqrt();
                    let (thin, dust, ozone) = air(at - GROUND);
                    thin_depth += (thin + ozone) * step;
                    dust_depth += DUST_SCATTER / DUST_ALBEDO * dust * step;
                }
                made.molecules.push(exp(-thin_depth));
                made.dust.push(dust_depth);
            }
        }
        let n = SPREAD_SIZE;
        made.spread = SPREAD_DUST.map(|amount| {
            (0..n * n)
                .map(|k| {
                    let mu = (k % n) as f32 / (n - 1) as f32 * 2. - 1.;
                    let up = ((k / n) as f32 / (n - 1) as f32).powi(2);
                    made.bounce(GROUND + (TOP - GROUND) * up, mu, amount)
                })
                .collect()
        });
        made
    }

    /// 同 [`super::Atmosphere::through`]，尘的倍数为 `amount`。
    pub fn through(&self, r: f32, mu: f32, amount: f32) -> Vec3 {
        let horizon = -(1. - (GROUND / r).powi(2)).max(0.).sqrt();
        let shown = ((mu - horizon) / 0.009 * 0.5 + 0.5).clamp(0., 1.);
        let v = ((r - GROUND) / (TOP - GROUND)).max(0.).sqrt();
        let u = clear_u(r, mu);
        let thin = sample(&self.molecules, CLEAR_SIZE, u, v);
        let depth = sample(&self.dust, CLEAR_SIZE, u, v);
        thin * exp(-depth * amount) * shown
    }

    /// 高次散射的亮度，除以天体的亮度。
    pub fn many(&self, r: f32, mu: f32, amount: f32) -> Vec3 {
        let v = ((r - GROUND) / (TOP - GROUND)).max(0.).sqrt();
        let read = |k: usize| sample(&self.spread[k], [SPREAD_SIZE; 2], mu * 0.5 + 0.5, v);
        let t = (amount - SPREAD_DUST[0]) / (SPREAD_DUST[1] - SPREAD_DUST[0]);
        read(0).lerp(read(1), t).max(Vec3::ZERO)
    }

    fn bounce(&self, r: f32, sun_mu: f32, amount: f32) -> Vec3 {
        const RAYS: usize = 64;
        let sun = Vec3::new((1. - sun_mu * sun_mu).max(0.).sqrt(), sun_mu, 0.);
        let at = Vec3::new(0., r, 0.);
        let (mut second, mut kept) = (Vec3::ZERO, Vec3::ZERO);
        for dir in sphere(RAYS) {
            let ground = to_ground(r, dir.y);
            let step = ground.unwrap_or_else(|| to_top(r, dir.y)) / 20.;
            let mut clear = Vec3::ONE;
            for k in 0..20 {
                let p = at + dir * ((k as f32 + 0.5) * step);
                let pr = p.length();
                let (thin, dust, ozone) = air(pr - GROUND);
                let dusty = DUST_SCATTER * (amount * dust);
                let loss = thin + dusty / DUST_ALBEDO + ozone;
                let scatter = thin + dusty;
                let fade = exp(-loss * step);
                let gain = clear * (Vec3::ONE - fade) / loss.max(Vec3::splat(1e-7));
                let lit = self.through(pr, sun.dot(p / pr), amount);
                second += gain * scatter * lit / (4. * PI);
                kept += gain * scatter;
                clear *= fade;
            }
            if ground.is_some() {
                let up = (at + dir * (step * 20.)).normalize();
                let mu = sun.dot(up);
                second += clear * self.through(GROUND, mu, amount) * mu.max(0.) * SOIL / PI;
            }
        }
        let (second, kept) = (second / RAYS as f32, kept / RAYS as f32);
        second / (Vec3::ONE - kept).max(Vec3::splat(1e-3))
    }

    /// 同 [`super::Atmosphere::sky`]，尘的倍数为 `amount`。
    pub fn sky(&self, height: f32, dir: Vec3, bodies: &[Body], steps: usize, amount: f32) -> Vec3 {
        let at = Vec3::new(0., GROUND + height, 0.);
        let ground = to_ground(at.y, dir.y);
        let step = ground.unwrap_or_else(|| to_top(at.y, dir.y)) / steps as f32;
        let (mut sum, mut clear) = (Vec3::ZERO, Vec3::ONE);
        for k in 0..steps {
            let p = at + dir * ((k as f32 + 0.5) * step);
            let r = p.length();
            let (thin, dust, ozone) = air(r - GROUND);
            let dusty = DUST_SCATTER * (amount * dust);
            let loss = thin + dusty / DUST_ALBEDO + ozone;
            let fade = exp(-loss * step);
            let gain = clear * (Vec3::ONE - fade) / loss.max(Vec3::splat(1e-7));
            for body in bodies {
                let c = dir.dot(body.dir);
                let mu = body.dir.dot(p / r);
                let once = thin * rayleigh_phase(c) + dusty * dust_phase(c);
                let many = (thin + dusty) * self.many(r, mu, amount);
                sum += gain * (once * self.through(r, mu, amount) + many) * body.light * PI;
            }
            clear *= fade;
        }
        sum
    }
}

#[cfg(test)]
mod tests;
