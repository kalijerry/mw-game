//! 声音所处的空间：方位、水下、室内、空气吸收与混响计算。混音器只做决定，滤波和混响由后端实现。

use crate::registry::clamp_unit;
use crate::spatial::{dot, safe_normalize, ListenerPose, SpatialMode, SpatialState, EPS};
use crate::Channel;

/// 水下听到的高频上限（赫兹）。
const UNDERWATER_HZ: f32 = 800.0;
/// 屋里听外面的环境声高频上限（赫兹）与音量系数。
const SHELTERED_HZ: f32 = 1_500.0;
const SHELTERED_GAIN: f32 = 0.6;
/// 最偏时的传统立体声声像，不把声音完全甩到一只耳朵。
const MAX_PAN: f32 = 0.8;
/// 近场平滑展开半径（格）；距离不超过此值时逐渐向全向展开。
const NEAR_FIELD_RADIUS: f32 = 1.5;
/// 开始出现明显空气高频吸收的距离（格）。
const AIR_START_DIST: f32 = 8.0;
/// 空气高频吸收达到最深截止频率的距离（格）。
const AIR_FAR_DIST: f32 = 64.0;
/// 空气吸收高频起点与最深截止频率（赫兹）。
const AIR_HIGH_HZ: f32 = 18_000.0;
const AIR_LOW_HZ: f32 = 2_400.0;
/// 头顶遮挡时的保底混响比例。
const SHELTERED_REVERB_FLOOR: f32 = 0.35;
/// 封闭空间允许的最大混响比例。
const MAX_ENCLOSURE_REVERB: f32 = 0.85;
/// 水下对空气混响比例的压低系数。
const UNDERWATER_REVERB_SCALE: f32 = 0.25;

/// 一条播放指令的空间效果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// 左右声像，`-1.0`（左）到 `1.0`（右）。
    pub pan: f32,
    /// 低通截止频率；`None` 表示不过滤。
    pub cutoff_hz: Option<f32>,
    /// 是否带室内的短混响。
    pub room: bool,
    /// 是否为具有三维方位的非界面声源。
    pub positioned: bool,
    /// 听者局部坐标单位向量 `[right, up, front]`。
    pub dir: [f32; 3],
    /// 声源到听者的三维欧氏距离（格，有限非负）。
    pub distance: f32,
    /// 近场展开系数（`0.0..=1.0`）：贴耳时接近 `1.0`，远场收窄为 `0.0`。
    pub spread: f32,
    /// 空间混响比例（`0.0..=1.0`），由遮挡状态与空间封闭度共同决定。
    pub reverb_mix: f32,
    /// 远距离空气高频吸收低通截止频率（赫兹）；近距离或无定位时为 `None`。
    pub air_absorption_hz: Option<f32>,
    /// 当前生效的空间音频渲染模式。
    pub mode: SpatialMode,
}

impl Default for Space {
    fn default() -> Self {
        Self {
            pan: 0.0,
            cutoff_hz: None,
            room: false,
            positioned: false,
            dir: [0.0, 0.0, 1.0],
            distance: 0.0,
            spread: 1.0,
            reverb_mix: 0.0,
            air_absorption_hz: None,
            mode: SpatialMode::Auto,
        }
    }
}

/// 听者所在的环境。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    pub underwater: bool,
    /// 头顶有遮挡。
    pub sheltered: bool,
}

/// 按环境、通道、听者姿态和声源坐标计算完整空间参数与附加音量系数。
pub(crate) fn place_spatial(
    state: &SpatialState,
    channel: Channel,
    at: Option<[f64; 3]>,
) -> (Space, f32) {
    let mut space = Space {
        mode: state.mode,
        ..Space::default()
    };
    let mut gain = 1.0;
    if channel == Channel::Ui {
        return (space, gain);
    }
    if let (Some(a), Some(l)) = (at, state.listener) {
        apply_position(&mut space, a, l, state.pose);
    }
    apply_environment(
        &mut space,
        &mut gain,
        state.surroundings,
        state.enclosure,
        channel,
    );
    (space, gain)
}

fn apply_position(space: &mut Space, a: [f64; 3], l: [f64; 3], pose: ListenerPose) {
    // 先用双精度相减，离世界原点再远方位也准。
    let [dx, dy, dz]: [f32; 3] = std::array::from_fn(|i| (a[i] - l[i]) as f32);
    if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
        return;
    }
    let dist = dx.hypot(dz).hypot(dy);
    if !dist.is_finite() {
        return;
    }
    let right_xz = pose.right_xz();
    // 一格半以内的声音（如自己的脚步）留在正中，再远才逐渐偏向一侧。
    let pan_dist = dx.hypot(dz).max(NEAR_FIELD_RADIUS);
    let pan = (dx * right_xz[0] + dz * right_xz[1]) / pan_dist * MAX_PAN;
    if pan.is_finite() {
        space.pan = pan.clamp(-MAX_PAN, MAX_PAN);
    }
    space.positioned = true;
    space.distance = dist;
    space.spread = near_field_spread(dist);
    space.air_absorption_hz = air_absorption(dist);
    if dist > EPS {
        let u = [dx / dist, dy / dist, dz / dist];
        let local = [dot(u, pose.right), dot(u, pose.up), dot(u, pose.forward)];
        space.dir = safe_normalize(local).unwrap_or([0.0, 0.0, 1.0]);
    }
}

fn apply_environment(
    space: &mut Space,
    gain: &mut f32,
    env: Surroundings,
    enclosure: f32,
    channel: Channel,
) {
    let floor = if env.sheltered {
        SHELTERED_REVERB_FLOOR
    } else {
        0.0
    };
    let dry_reverb = (clamp_unit(enclosure) * MAX_ENCLOSURE_REVERB)
        .max(floor)
        .clamp(0.0, MAX_ENCLOSURE_REVERB);
    if env.underwater {
        space.cutoff_hz = Some(UNDERWATER_HZ);
        space.reverb_mix = (dry_reverb * UNDERWATER_REVERB_SCALE).clamp(0.0, MAX_ENCLOSURE_REVERB);
    } else {
        if env.sheltered {
            if channel == Channel::Ambient {
                space.cutoff_hz = Some(SHELTERED_HZ);
                *gain = SHELTERED_GAIN;
            } else {
                space.room = true;
            }
        }
        space.reverb_mix = dry_reverb;
    }
}

/// 近场展开系数：距离 `0` 时为 `1.0`，沿三次平滑曲线在 `NEAR_FIELD_RADIUS` 处收窄为 `0.0`。
fn near_field_spread(dist: f32) -> f32 {
    if !dist.is_finite() || dist <= 0.0 {
        return 1.0;
    }
    let t = (dist / NEAR_FIELD_RADIUS).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// 远距离空气高频吸收低通截止频率（赫兹）；近距离或非法距离返回 `None`。
fn air_absorption(dist: f32) -> Option<f32> {
    if !dist.is_finite() || dist <= AIR_START_DIST {
        return None;
    }
    let t = ((dist - AIR_START_DIST) / (AIR_FAR_DIST - AIR_START_DIST)).clamp(0.0, 1.0);
    let hz = AIR_HIGH_HZ * (AIR_LOW_HZ / AIR_HIGH_HZ).powf(t);
    hz.is_finite().then_some(hz.clamp(AIR_LOW_HZ, AIR_HIGH_HZ))
}
