//! 机器群的三档细节：分档常量、体量缩放、距离回差与各档实体清单入口。

use super::fill::turned_box;
use super::{Group, Placed, Rig};
use crate::voxel::rig::Solid;
use glam::{DVec3, Vec3};
use std::borrow::Cow;
use std::collections::HashMap;

/// 每个部件建几档形状：近、中、远。
pub const LOD_COUNT: usize = 3;
/// 近档距离阈值（格）。
pub const NEAR_DIST: f32 = 16.;
/// 中档距离阈值（格）；超过它进入远档。
pub const MID_DIST: f32 = 48.;
/// 体量系数除数（格）：`max(1, 最长边 ÷ SIZE_SCALE_DIVISOR)`。
/// 例如 30 格高的高炉系数为 3.75，近/中阈值约为 60/180 格。
pub const SIZE_SCALE_DIVISOR: f32 = 8.;
/// 档位边界回差（格，随体量系数同比例放大），避免边界往返闪烁。
pub const TIER_HYSTERESIS: f32 = 2.;
/// 中档仍投射低一档影子的距离上限倍率（相对近档阈值）。
pub const SHADOW_MID_SCALE: f32 = 1.5;
/// 回差表保留最近多少次 `pose` 未出现的机器，兼顾分批调用与内存上限。
const HISTORY_KEEP_FRAMES: u64 = 64;

/// 机器部件的细节档位，数值同时作为相对 `Part::shape` 的下标偏移。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Tier {
    /// 近档（细形状，投射同档影子）。
    Near = 0,
    /// 中档（简化形状，必要时投射远档影子）。
    Mid = 1,
    /// 远档（最简轮廓，不投射影子）。
    Far = 2,
}

impl Tier {
    /// 三档顺序，用于构建和上传形状。
    pub const ALL: [Self; LOD_COUNT] = [Self::Near, Self::Mid, Self::Far];

    /// 相对部件基准形状下标的偏移量。
    #[inline]
    pub const fn offset(self) -> u32 {
        self as u32
    }

    /// 该档位构建时是否使用原有的粗面片风格。
    #[inline]
    pub const fn coarse_mesh(self) -> bool {
        !matches!(self, Self::Near)
    }
}

/// 按机器最长边计算距离放大系数，小机器至少为 1。
#[inline]
pub fn size_scale(size: [u32; 3]) -> f32 {
    let longest = size[0].max(size[1]).max(size[2]) as f32;
    (longest / SIZE_SCALE_DIVISOR).max(1.)
}

/// 给出某一档位要构建的实体清单。
///
/// 本单先原样返回 `group.solids`（画面等同原有细/粗形状），留给自动简化与手做低模子单替换。
pub fn lod_solids(group: &Group, _tier: Tier) -> Cow<'_, [Solid]> {
    Cow::Borrowed(&group.solids)
}

/// 眼睛到机器**占用外框**最近点的距离（格）。
///
/// 外框与 `Rig::stand` 一致：按 `turns` 交换宽深后再绕 `at` 施加 `tilt`，
/// 与放宽过的视锥剔除外框分开计算。
pub fn occupied_distance(rig: &Rig, placed: &Placed, eye: DVec3) -> f32 {
    let [w, h, d] = rig.size.map(|n| n as f32);
    let (tw, td) = if placed.turns % 2 == 0 {
        (w, d)
    } else {
        (d, w)
    };
    let (lo, hi) = turned_box(placed.tilt, Vec3::ZERO, Vec3::new(tw, h, td));
    let at = (DVec3::from(placed.at) - eye).as_vec3();
    Vec3::ZERO.clamp(at + lo, at + hi).length()
}

/// 按最近点距离、体量系数与上一帧档位选出本帧档位（带边界回差）。
pub fn select_tier(away: f32, scale: f32, prev: Option<Tier>) -> Tier {
    let near = NEAR_DIST * scale;
    let mid = MID_DIST * scale;
    let band = TIER_HYSTERESIS * scale;
    match prev {
        None => {
            if away <= near {
                Tier::Near
            } else if away <= mid {
                Tier::Mid
            } else {
                Tier::Far
            }
        }
        Some(Tier::Near) => {
            if away <= near + band {
                Tier::Near
            } else if away <= mid + band {
                Tier::Mid
            } else {
                Tier::Far
            }
        }
        Some(Tier::Mid) => {
            if away <= near - band {
                Tier::Near
            } else if away > mid + band {
                Tier::Far
            } else {
                Tier::Mid
            }
        }
        Some(Tier::Far) => {
            if away <= near - band {
                Tier::Near
            } else if away <= mid - band {
                Tier::Mid
            } else {
                Tier::Far
            }
        }
    }
}

/// 每台机器上一帧档位的只读快照与滚动清理表（线程间只读共享，结束后单线程合并）。
#[derive(Default)]
pub(super) struct TierHistory {
    entries: HashMap<u64, (Tier, u64)>,
    frame: u64,
}

impl TierHistory {
    #[inline]
    pub(super) fn get(&self, id: u64) -> Option<Tier> {
        self.entries.get(&id).map(|(tier, _)| *tier)
    }

    pub(super) fn commit(&mut self, shares: impl IntoIterator<Item = (u64, Tier)>) {
        self.frame = self.frame.wrapping_add(1);
        let now = self.frame;
        for (id, tier) in shares {
            self.entries.insert(id, (tier, now));
        }
        if now % HISTORY_KEEP_FRAMES == 0 {
            self.entries
                .retain(|_, (_, seen)| now.wrapping_sub(*seen) <= HISTORY_KEEP_FRAMES);
        }
    }
}
