//! 只调节辅助骨骼的弹簧。投影、倒影和监控仍拿到完整的、跟随人体的网格。

use super::{Dresser, Worn};
use crate::voxel::Frustum;
use glam::{DVec3, Vec3};

/// 近处全幅，走远时先减小摆幅，到远端不再求解。距离单位为格。
const NEAR: f32 = 12.;
const FAR: f32 = 32.;
/// 以脚为中心放宽视锥边缘，给转身、跳跃和伸出身体的配饰留空间。
const REACH: Vec3 = Vec3::splat(3.);
/// 突然转开镜头也要渐变，不能直接丢掉正在摆动的历史。
const FADE_SECONDS: f32 = 0.15;

/// 配饰二次运动的预算。各档都按同一时钟播放造型自身的关键帧。
#[derive(Clone, Copy, Default)]
pub enum DrapeBudget {
    /// 不限制，供没有镜头的预览和基准对照使用。
    #[default]
    Full,
    /// 部件刚性地跟随关键帧目标。
    Fixed,
    /// 依主镜头的距离和可见性决定弹簧开销。
    Camera {
        /// 双精度世界坐标。
        eye: DVec3,
        /// 以镜头为原点的视锥。
        frustum: Frustum,
    },
}

impl DrapeBudget {
    pub(super) fn strength(self, feet: DVec3) -> f32 {
        match self {
            Self::Full => 1.,
            Self::Fixed => 0.,
            Self::Camera { eye, frustum } => {
                let offset = (feet - eye).as_vec3();
                if offset.length_squared() >= FAR * FAR
                    || !frustum
                        .intersects_aabb((offset - REACH).to_array(), (offset + REACH).to_array())
                {
                    return 0.;
                }
                ((FAR - offset.length()) / (FAR - NEAR)).min(1.)
            }
        }
    }
}

impl Worn {
    pub(super) fn fade(&mut self, target: f32, dt: f32) -> f32 {
        // 新出现和传送重置都直接从当前目标开始，不回补离开期间的步数。
        if dt > 0. && dt <= 0.2 {
            let step = dt / FADE_SECONDS;
            self.weight += (target - self.weight).clamp(-step, step);
        }
        let t = self.weight;
        if t == 0. && !self.tails.is_empty() {
            self.tails = Vec::new();
        }
        t * t * (3. - 2. * t)
    }
}

/// 帧结束后仍驻留的配饰状态。统计不包含人体、共享资源与分配器开销。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrapeStats {
    /// 穿着自制造型的人数。
    pub wearers: usize,
    /// 造型附带的盒子数。
    pub parts: usize,
    /// 造型附带的关节数。
    pub joints: usize,
    /// 当前保留运动历史的弹簧数。
    pub springs: usize,
    /// 每人键值、关节矩阵和弹簧数组容量的字节数之和，不含树节点空位。
    pub bytes: usize,
}

impl Dresser {
    /// 为后续帧设置预算。跟随相机时每帧在拼网格前传入更新后的视锥。
    pub fn set_budget(&mut self, budget: DrapeBudget) {
        self.budget = budget;
    }

    /// 仅在请求统计时遍历，正常帧不额外计数。
    pub fn drape_stats(&self) -> DrapeStats {
        let mut usage = DrapeStats::default();
        for state in self.states.values() {
            usage.wearers += 1;
            usage.parts += state.outfit.parts.len();
            usage.joints += state.outfit.joints.len();
            usage.springs += state.tails.iter().flatten().count();
            usage.bytes += size_of::<(u64, Worn)>()
                + state.transforms.capacity() * size_of::<glam::Affine3A>()
                + state.tails.capacity() * size_of::<Option<super::Tail>>();
        }
        usage
    }
}
