//! 车轮站得稳不稳：几个轮子踩出的地面朝向，以及刹多狠会翻过去。
use crate::grid::mid;
use crate::skin::point;
use crate::wheel::Wheel;
use rapier3d::prelude::Vector;

/// 刹车力最多用到翻倒临界值的几成。
const TIP_MARGIN: f32 = 0.8;

/// 着地的轮子踩出的地面朝哪边，车身坐标。只有一排轮子着地时看不出来。
///
/// 台阶一样的坡每一级都是平的，要看几个轮子高低差多少才知道坡度。各轮高低用上一步的。
pub(crate) fn bed(wheels: &[Wheel]) -> Option<Vector> {
    let feet: Vec<Vector> = (wheels.iter().filter(|w| w.ground))
        .map(|w| point(mid(w.cell)) - Vector::Y * w.droop)
        .collect();
    let mean = feet.iter().copied().sum::<Vector>() / feet.len().max(1) as f32;
    let sum = |a: fn(Vector) -> f32, b: fn(Vector) -> f32| {
        let each = feet.iter().map(|p| a(*p - mean) * b(*p - mean));
        each.sum::<f32>()
    };
    let (xx, xz, zz) = (
        sum(|d| d.x, |d| d.x),
        sum(|d| d.x, |d| d.z),
        sum(|d| d.z, |d| d.z),
    );
    let (xy, zy) = (sum(|d| d.x, |d| d.y), sum(|d| d.z, |d| d.y));
    let det = xx * zz - xz * xz;
    let slope = Vector::new(zy * xz - xy * zz, det, xy * xz - zy * xx);
    (det > 0.1).then(|| slope.normalize())
}

/// 刹车力最多是轮上压力的几倍，再大车就会绕着前轮翻过去。
///
/// `feet` 是着地的轮子踩在哪，`way` 是车往哪边走，`n` 是地面法线。压力全在最前面那排轮子上时，
/// 压力把车身按回去的力矩也比刹车掀起来的大，所以后轮离地也会落回来。
/// 看不出支点时给一个有限的大数，轮上没压力时乘出来还是零。
pub(crate) fn tip_limit(feet: &[Vector], center: Vector, way: Vector, n: Vector) -> f32 {
    let front = (feet.iter()).max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)));
    let Some(&foot) = front else {
        return f32::MAX;
    };
    let (reach, height) = ((foot - center).dot(way), (center - foot).dot(n));
    if height <= 0.0 {
        return f32::MAX;
    }
    TIP_MARGIN * reach.max(0.0) / height
}
