//! 外露面的缓存：水阻和气阻共用。大载具把同朝向的面按块合并，只对水线附近逐面算。
//!
//! 合并后的面组在面积形心取一次速度。直线运动时与逐面累加一致；
//! 转动时丢掉块内的速度差，误差随船变大而变小。
use super::tree::{Level, Sum, Tree, BULK_OVER};
use crate::body::Frame;
use crate::skin::Face;
use rapier3d::prelude::Vector;

/// 一个面，或同一朝向、同样浸水的一组面。
#[derive(Clone, Copy, Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct Patch {
    pub dir: u8,
    /// 面积形心（载具局部坐标）。
    pub at: Vector,
    /// 面数。
    pub count: f32,
    /// 水阻有效面积。
    pub area: f32,
    /// 有效面积乘水阻系数（系数下限 0.1）。
    pub water_cd: f32,
    /// 有效面积乘气阻系数。
    pub air_cd: f32,
}

impl Patch {
    fn one(face: &Face) -> Self {
        Self {
            dir: face.dir,
            at: face.at,
            count: 1.0,
            area: face.area,
            water_cd: face.area * face.drag_coeff.max(0.1),
            air_cd: face.aero_area * face.drag_coeff,
        }
    }
}

/// 六个朝向各一组。
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct Sides([Patch; 6]);

impl Sum<Face> for Sides {
    fn add(&mut self, face: &Face) {
        let one = Patch::one(face);
        let side = &mut self.0[face.dir as usize];
        let area = side.area + one.area;
        side.at += (one.at - side.at) * (one.area / area);
        side.dir = one.dir;
        side.count += 1.0;
        side.area = area;
        side.water_cd += one.water_cd;
        side.air_cd += one.air_cd;
    }
}

/// 阻力用的外表面缓存。舵面和翼面的宽面由 `aero.rs` 结算，这里不留。
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) enum Skin {
    Each(Vec<Face>),
    Bulk(Tree<Face, Sides>),
    /// 仅本步有效。浸没比例与轨道速度共同取样一次，供气阻、水阻及两次限幅统计复用。
    Sampled(Vec<(Patch, f32, Vector)>),
}

impl Default for Skin {
    fn default() -> Self {
        Self::Each(Vec::new())
    }
}

impl Skin {
    pub fn new(mut faces: Vec<Face>) -> Self {
        faces.retain(|f| !f.broad_foil);
        if faces.len() <= BULK_OVER {
            return Self::Each(faces);
        }
        Self::Bulk(Tree::new(faces, |f| f.at))
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Each(faces) => faces.is_empty(),
            Self::Bulk(tree) => tree.items.is_empty(),
            Self::Sampled(patches) => patches.is_empty(),
        }
    }

    pub fn for_step<'a>(&'a self, f: &Frame, scratch: &'a mut Skin) -> &'a Skin {
        if f.water().waves.is_none() {
            return self;
        }
        if !matches!(scratch, Self::Sampled(_)) {
            *scratch = Self::Sampled(Vec::new());
        }
        if let Self::Sampled(patches) = scratch {
            patches.clear();
            self.visit_flow(f, |patch, wet, velocity| {
                patches.push((patch, wet, velocity))
            });
        }
        scratch
    }

    /// 依次给出各面（组）和它没在水里的比例。
    pub fn visit(&self, f: &Frame, mut take: impl FnMut(Patch, f32)) {
        self.visit_flow(f, |patch, wet, _| take(patch, wet));
    }

    pub fn visit_flow(&self, f: &Frame, mut take: impl FnMut(Patch, f32, Vector)) {
        let surface = |at: Vector, level: Level| {
            let p = f.out(at);
            let Some(h) = level.level(f, p) else {
                return (0.0, Vector::ZERO);
            };
            let mut d = h - p.y;
            let mut v = Vector::ZERO;
            if let Some(w) = &f.water().waves {
                if d < -0.5 - w.amplitude() as f32 {
                    return (0.0, Vector::ZERO);
                }
                let s = w.sample([p.x.into(), p.y.into(), p.z.into()], h.into());
                d = (s.height - f64::from(p.y)) as f32;
                v = Vector::from(s.velocity.map(|x| x as f32));
            }
            ((d * f.water().normal.y + 0.5).clamp(0.0, 1.0), v)
        };
        match self {
            Self::Sampled(patches) => {
                for &(patch, wet, v) in patches {
                    take(patch, wet, v);
                }
            }
            Self::Each(faces) => {
                for face in faces {
                    let (wet, v) = surface(face.at, Level::Mixed);
                    take(Patch::one(face), wet, v);
                }
            }
            Self::Bulk(tree) => {
                let take = std::cell::RefCell::new(take);
                tree.walk(
                    f,
                    |node, level| {
                        let (min, max) = node.depths(f, level);
                        let wet = if max <= -0.5 {
                            0.0
                        } else if min >= 0.5 {
                            1.0
                        } else {
                            return false;
                        };
                        for side in node.sum.0.iter().filter(|s| s.count > 0.0) {
                            let v = if wet > 0.0 && f.water().waves.is_some() {
                                surface(side.at, level).1
                            } else {
                                Vector::ZERO
                            };
                            (take.borrow_mut())(*side, wet, v);
                        }
                        true
                    },
                    |face, level| {
                        let (wet, v) = surface(face.at, level);
                        (take.borrow_mut())(Patch::one(face), wet, v);
                    },
                );
            }
        }
    }
}
