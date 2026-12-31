//! 把这一帧会动的东西列成投射体：画什么、占哪里、内容变没变。坐标都减过渲染原点。
use super::Inputs;
use glam::Vec3;
use std::ops::Range;

/// 每盏灯最多收几项，超出时留离灯近的。
const MOST: usize = 256;

#[derive(Clone)]
pub(in crate::voxel) enum Source {
    Seen(Range<u32>),
    Unseen(Range<u32>),
    Creature { shape: u32, instance: u32 },
    Part { shape: u32, instance: u32 },
}

pub(in crate::voxel) struct Caster {
    pub source: Source,
    pub low: Vec3,
    pub high: Vec3,
    pub hash: u64,
}

/// 两个轴对齐盒子碰不碰得着。
pub(in crate::voxel) fn overlaps(within: [Vec3; 2], low: Vec3, high: Vec3) -> bool {
    low.cmple(within[1]).all() && high.cmpge(within[0]).all()
}

/// 只收和 `within` 碰得着的。
pub(super) fn all(inputs: &Inputs<'_>, within: [Vec3; 2], out: &mut Vec<Caster>) {
    for (ring, unseen) in [(inputs.dynamic, false), (inputs.unseen, true)] {
        let near = ring.clusters().iter();
        let near = near.filter(|c| overlaps(within, c.low, c.high));
        out.extend(near.map(|c| Caster {
            source: if unseen {
                Source::Unseen(c.indices.clone())
            } else {
                Source::Seen(c.indices.clone())
            },
            low: c.low,
            high: c.high,
            hash: c.hash,
        }));
    }
    inputs.creatures.lamp_casters(inputs.origin, within, out);
    inputs.parts.lamp_casters(within, out);
}

/// 离灯 `reach` 以内的投射体。机器部件把灯包在里面时不收：发光机器的外壳不能闷死自己的灯。
pub(super) fn near(casters: &[Caster], at: Vec3, reach: f32, out: &mut Vec<(f32, u32)>) {
    out.clear();
    out.extend(casters.iter().enumerate().filter_map(|(i, c)| {
        let away = at.clamp(c.low, c.high).distance_squared(at);
        let houses = matches!(c.source, Source::Part { .. }) && away == 0.;
        (away <= reach * reach && !houses).then_some((away, i as u32))
    }));
    if out.len() > MOST {
        out.select_nth_unstable_by(MOST, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        out.truncate(MOST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(source: Source, x: f32) -> Caster {
        Caster {
            source,
            low: Vec3::new(x, 0., 0.),
            high: Vec3::new(x + 1., 1., 1.),
            hash: 1,
        }
    }

    #[test]
    fn a_part_around_the_lamp_casts_nothing_but_others_do() {
        let part = Source::Part {
            shape: 0,
            instance: 0,
        };
        let casters = [
            at(part.clone(), 0.),
            at(Source::Seen(0..3), 0.),
            at(part, 3.),
        ];
        let mut out = Vec::new();
        near(&casters, Vec3::splat(0.5), 15., &mut out);
        let kept: Vec<u32> = out.iter().map(|p| p.1).collect();
        assert_eq!(kept, [1, 2]);
    }

    #[test]
    fn only_the_nearest_casters_within_reach_are_kept() {
        let casters: Vec<_> = (0..400)
            .map(|k| at(Source::Seen(0..3), (399 - k) as f32 * 0.02))
            .chain([at(Source::Seen(0..3), 40.)])
            .collect();
        let mut out = Vec::new();
        near(&casters, Vec3::new(-1., 0., 0.), 15., &mut out);
        assert_eq!(out.len(), MOST);
        assert!(out
            .iter()
            .all(|&(_, i)| (400 - MOST..400).contains(&(i as usize))));
    }
}
