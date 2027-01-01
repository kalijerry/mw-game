//! 这一刻照亮世界的光：太阳、月亮、天空各来多少。全部由 [`super::atmosphere`] 算出，
//! 所以地面、云、雾和天空的颜色总是对得上。亮度的单位：正午太阳下的白色方块约为 1。
use super::atmosphere::physical::{dust_amount, PhysicalAir};
use super::atmosphere::{Atmosphere, Body, GROUND};
use super::sky::SkyState;
use super::tint::{blush, calmed, enrich, gilded, luma, open_light, richness};
use glam::Vec3;
use std::f32::consts::PI;

mod gather;
use gather::{basis, gather};

/// 大气外的阳光。略偏暖，正午落到地面接近白色。
const SUN: Vec3 = Vec3::new(1.38, 1.27, 1.24);
/// 月光。真实的月光只有阳光的四十万分之一，这里按人眼适应后的感觉放大，并偏蓝。
const MOON: Vec3 = Vec3::new(0.0050, 0.0075, 0.0123);
/// 月光落到地上、照到云上，比散在空气里的再亮几倍：夜空要暗，岸边的石头要看得见。
const MOON_GROUND: f32 = 4.4;
const MOON_CLOUD: f32 = 1.2;
/// 没有日月时夜空自己的微光。
const NIGHT: Vec3 = Vec3::new(0.00026, 0.00042, 0.00078);
/// 看天空时离地多高，千米。
pub const EYE_HEIGHT: f32 = 0.2;
/// 云按这个高度取光，千米：比它实际画的位置高，日落后还能亮一会儿。
const CLOUD_HEIGHT: f32 = 2.;
/// 光线再斜也按这个高度投影，影子不会长到无穷远。
const LOWEST: f32 = 0.07;
/// 日光照到的云往下看有照着它的光的几成亮。眼睛会适应满天的红光，草看着仍是绿的，所以颜色另外收淡。
const CLOUD_GLOW: f32 = 0.35;
/// 全阴时云缝里漏下来的直射光有多亮。周围都暗，眼睛看着比晴天的还亮，所以大于 1。
const THROUGH_CLOUD: f32 = 1.3;
/// 雷暴时的。
const THROUGH_STORM: f32 = 0.2;
/// 全阴时地面平均照到几成漏下来的光，其余被云影盖住。
const GAPS: f32 = 0.16;

/// 云和薄霭添的散光，朝上的面比朝侧面的多这么几成，朝下的少这么几成。
const OPEN_TOP: f32 = 0.1;

/// 物理大气固定的补浓倍数。
const PHYSICAL_RICH: f32 = 1.3;

/// 天空和主光用哪套空气。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AirModel {
    /// 固定的空气，颜色另外手调。
    #[default]
    Tuned,
    /// 尘随天气变化，颜色全部由散射算出。
    Physical,
}

/// 太阳或月亮。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    pub body: Body,
    /// 穿过大气落到地面、照在正对着的白面上的亮度，不计云。
    pub ground: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Daylight {
    pub sun: Shine,
    pub moon: Shine,
    /// 投下影子的那一个：方向已抬到能投影的高度，亮度是云影之外的地方的。
    pub main: Body,
    /// `main` 是太阳还是月亮。
    pub by_sun: bool,
    /// 照到云上的光，不计云自己的遮挡。
    pub cloud: Vec3,
    /// 天光落在朝各方向的白面上的亮度，球谐系数，按 1、y、z、x、xy、yz、3z²−1、xz、x²−y² 排列。
    pub sky: [Vec3; 9],
    /// 阴天的程度，0..1。
    pub overcast: f32,
    /// 天空、日光和云的颜色补浓几倍；太阳越低越浓，见 `tint.rs`。
    pub rich: f32,
    /// 天空、日光和云再乘上的颜色；平时是白，见 `tint.rs`。
    pub blush: Vec3,
    pub model: AirModel,
    /// 物理大气里尘的倍数；另一套为 0。
    pub dust: f32,
    /// 地面高处空气被弹了多次的光照亮到几成（日月合计，已补浓）；另一套为 0。
    pub many: Vec3,
}

impl Daylight {
    pub fn of(state: &SkyState) -> Self {
        Self::of_air(state, AirModel::Tuned)
    }

    pub fn of_air(state: &SkyState, model: AirModel) -> Self {
        Self::of_air_with_moon(state, model, 1.)
    }

    /// 月相先衰减大气外月光。地面、云、天空球谐和主光切换共用同一份光源。
    pub fn of_air_with_moon(state: &SkyState, model: AirModel, moon_gain: f32) -> Self {
        let physical =
            (model == AirModel::Physical).then(|| (PhysicalAir::shared(), dust_amount(state)));
        let tuned = physical.is_none().then(Atmosphere::shared);
        let through = |r: f32, mu: f32| match (physical, tuned) {
            (Some((air, k)), _) => air.through(r, mu, k),
            (_, Some(air)) => air.through(r, mu),
            _ => unreachable!("两套大气总有一套"),
        };
        let dir = Vec3::from(state.sun_dir);
        let shine = |dir: Vec3, light: Vec3| Shine {
            ground: light * through(GROUND, dir.y),
            body: Body { dir, light },
        };
        let sun = shine(dir, SUN);
        let phase = if moon_gain.is_finite() {
            moon_gain.clamp(0., 1.)
        } else {
            1.
        };
        let mut moon = shine(opposite(dir), MOON * phase);
        // 夜里的眼睛分不清颜色，低垂的月亮照出来的也是冷光，不发黄发绿。
        let cold = |c: Vec3, gain: f32| MOON * (gain * luma(c) / luma(MOON));
        moon.ground = cold(moon.ground, MOON_GROUND);
        let (rich, blush) = if physical.is_some() {
            (PHYSICAL_RICH, Vec3::ONE)
        } else {
            (
                richness(dir.y, state.mood.dust),
                blush(dir.y, state.mood.dust),
            )
        };
        let overcast = state.overcast.clamp(0., 1.);
        let thick = state.storm.clamp(0., 1.);
        let kept = THROUGH_CLOUD + (THROUGH_STORM - THROUGH_CLOUD) * thick;
        let open = 1. - (1. - kept) * overcast;
        let above = |s: &Shine| s.body.light * through(GROUND + CLOUD_HEIGHT, s.body.dir.y);
        // 比的是云那么高的地方：太阳先照到云，再照到地面。交接时两者都贴着地平线，
        // 地面上几乎没有直射光，看不出切换。
        let lead = if luma(above(&sun)) >= luma(above(&moon)) {
            sun
        } else {
            moon
        };
        // 月光本来就冷，只把白天的日光往暖白收。
        let sunny = |c: Vec3| if lead == moon { c } else { calmed(c, dir.y) };
        let main = Body {
            dir: casting(lead.body.dir),
            light: sunny(enrich(lead.ground, rich) * blush) * open,
        };
        let falling = above(&lead);
        let falling = if lead == moon {
            cold(falling, MOON_CLOUD)
        } else {
            falling
        };
        let cloud = sunny(enrich(falling, rich) * blush);
        let bodies = [sun.body, moon.body];
        let fill = if physical.is_some() {
            Vec3::ONE
        } else {
            gilded(dir.y, state.mood.dust).lerp(Vec3::ONE, overcast)
        };
        // 太阳低时地面只剩天光，头顶烧红的云也在往下照；太阳高时它的份量不值一提。
        let low = 1. - ((dir.y - 0.07) / 0.08).clamp(0., 1.);
        let cover = 0.4 * (state.mood.heaps + state.mood.veils) * low * (1. - overcast);
        let glowing = if lead == moon {
            (Vec3::ZERO, 0.)
        } else {
            (
                Vec3::splat(luma(falling)).lerp(falling, 0.3) * CLOUD_GLOW,
                cover,
            )
        };
        let upper = |d: Vec3| match (physical, tuned) {
            (Some((air, k)), _) => air.sky(EYE_HEIGHT, d, &bodies, 12, k),
            (_, Some(air)) => air.sky(EYE_HEIGHT, d, &bodies, 12),
            _ => unreachable!("两套大气总有一套"),
        };
        let direct = bodies
            .iter()
            .map(|b| b.light * through(GROUND, b.dir.y) * b.dir.y.max(0.))
            .sum();
        let many = physical.map_or(Vec3::ZERO, |(air, k)| {
            let lit: Vec3 = bodies
                .iter()
                .map(|b| air.many(GROUND, b.dir.y, k) * b.light * PI)
                .sum();
            enrich(lit, rich)
        });
        let mut sky =
            gather(upper, direct, main, overcast, state.storm, glowing).map(|c| c * blush * fill);
        let white = open_light(dir.y) * (1. - overcast);
        sky[0] += white;
        sky[1] += white * OPEN_TOP;
        Self {
            sky,
            model,
            dust: physical.map_or(0., |(_, k)| k),
            many,
            sun,
            moon,
            main,
            by_sun: lead != moon,
            cloud,
            overcast,
            rich,
            blush,
        }
    }

    /// 只把日月和主光转到太阳在 `sun` 时的方向，颜色不变。差得不远时用，比重算便宜得多。
    pub fn turn(&mut self, sun: Vec3) {
        (self.sun.body.dir, self.moon.body.dir) = (sun, opposite(sun));
        self.main.dir = casting(self.bodies()[usize::from(!self.by_sun)].dir);
    }

    pub fn bodies(&self) -> [Body; 2] {
        [self.sun.body, self.moon.body]
    }

    /// 夜空自己的微光。
    pub fn night() -> Vec3 {
        NIGHT
    }

    /// 天光落在朝 `n` 的白面上的亮度。着色器里有同一条公式。
    pub fn sky_on(&self, n: Vec3) -> Vec3 {
        let basis = basis(n);
        (0..9)
            .map(|k| self.sky[k] * basis[k])
            .sum::<Vec3>()
            .max(Vec3::ZERO)
    }

    /// 主光算上云影的平均亮度，给不看云影图的地方用。
    pub fn main_on_average(&self) -> Vec3 {
        self.main.light * (1. - (1. - GAPS) * self.overcast)
    }

    /// 主光相对正午的强弱，0..1。
    pub fn strength(&self) -> f32 {
        luma(self.main_on_average()).min(1.)
    }
}

/// 月亮大致在太阳对面，偏开一些，免得总是满天正中。
fn opposite(sun: Vec3) -> Vec3 {
    (-sun + Vec3::new(0., 0., 0.35)).normalize()
}

/// 投影子的方向：太低时抬到能投影的高度。
fn casting(dir: Vec3) -> Vec3 {
    let rise = dir.y.max(LOWEST);
    let flat = Vec3::new(dir.x, 0., dir.z).normalize_or(Vec3::X);
    flat * (1. - rise * rise).max(0.).sqrt() + Vec3::Y * rise
}

#[cfg(test)]
mod tests;
