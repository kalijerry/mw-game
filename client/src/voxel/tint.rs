//! 天空、日光和云的颜色怎么调：补浓、晚霞的红、阴天的灰。纯计算，供 [`super::daylight`] 用。
use glam::Vec3;

pub(super) fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// 色调曲线会冲淡颜色，要先补浓。太阳贴着地平线时补得最多，晚霞才够金够红。
/// 空气里的 `dust` 多时少补：蓝光留着，太阳周围才是灰红，不是亮黄。
pub(super) fn richness(height: f32, dust: f32) -> f32 {
    let t = 1. - ((height - 0.05) / 0.45).clamp(0., 1.);
    let up = ((height + 0.2) / 0.2).clamp(0., 1.);
    1.22 + (0.5 - 0.62 * dust) * t * t * up
}

/// 太阳只剩几度高时，低空的尘埃把黄绿光也滤掉，天边由金转红，蓝天偏紫。
/// 空气里的 `dust` 多时红得更早。
pub(super) fn blush(height: f32, dust: f32) -> Vec3 {
    let ease = |x: f32| {
        let t = x.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    // 太阳一落山红色就从头顶退掉，只剩天边那一线，天又变蓝。
    let low =
        ease((0.13 + 0.20 * dust - height) / (0.10 + 0.08 * dust)) * ease((height + 0.10) / 0.10);
    // 贴着地平线的红最浓；尘多的日子红得早，但淡一些，偏粉。
    let red = Vec3::new(1., 0.32, 0.36).lerp(Vec3::new(1., 0.42, 0.48), dust);
    // 夜里整片天偏冷，天边不泛黄绿。
    let night = Vec3::new(0.84, 0.93, 1.10);
    Vec3::ONE
        .lerp(red, low)
        .lerp(night, ease((-0.10 - height) / 0.15))
}

/// 晴天太阳低垂时，四面照到阴影里的光也是金的：天边、云底、草尖都在反这一片暖光。
/// 只差几度落山时最浓，落山后退掉；空气里的 `dust` 多时另有红色，少加一些。
pub(super) fn gilded(height: f32, dust: f32) -> Vec3 {
    let ease = |x: f32| {
        let t = x.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let low = ease((0.36 - height) / 0.22) * ease((height + 0.02) / 0.08);
    Vec3::ONE.lerp(Vec3::new(1.04, 0.86, 0.50), low * (1. - 0.6 * dust))
}

/// 不改亮度，只把颜色拉浓。
pub(super) fn enrich(c: Vec3, rich: f32) -> Vec3 {
    Vec3::splat(luma(c)).lerp(c, rich).max(Vec3::ZERO)
}

fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// 白天晒在东西上的日光：暖白，亮度为 1。
const SUN_WHITE: Vec3 = Vec3::new(1.08, 0.99, 0.86);
/// 太阳高时往暖白收几成。
const SUN_CALM: f32 = 0.65;

/// 白天的日光往暖白收，亮度不变：补浓是为晚霞配的，太阳一高就把沙地和泥土都染成橙的。
/// 太阳越低收得越少，黄昏照旧。
pub(super) fn calmed(c: Vec3, height: f32) -> Vec3 {
    c.lerp(SUN_WHITE * luma(c), SUN_CALM * ease(0.10, 0.42, height))
}

/// 晴天的云和薄霭四面散下来的光，落在竖直的白面上有多亮。只算蓝天的话，背光处只有晒着的地方的十几分之一，
/// 草根和树下就成了黑的。太阳越低越少，黄昏时没有。
pub(super) fn open_light(height: f32) -> Vec3 {
    Vec3::new(0.225, 0.260, 0.305) * ease(0.08, 0.45, height)
}

/// 厚云透下来的光偏什么颜色，亮度不变。白天青灰，太阳低时像隔着一层奶油。着色器里有同一条公式。
pub(super) fn overcast_tint(height: f32) -> Vec3 {
    let t = ((height - 0.36) / 0.28).clamp(0., 1.);
    Vec3::new(1.01, 1.02, 0.76).lerp(Vec3::new(0.71, 1.02, 1.27), t * t * (3. - 2. * t))
}
