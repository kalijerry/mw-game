//! 联机镜像的权威物理步采样锚点与参考系样本缓存。
//!
//! 仅由 [`super::Playback::take`] 写入服务端权威 `(time_ms, pose)`；
//! 严禁在 [`super::Playback::show`] 中从插值姿态求导。
use super::MOST_LAG;
use crate::fleet::{Fleet, State};
use mw_motion::Pose;
use mw_physics::{FrameAnchor, FrameSample};
use mw_space_store::SpaceKey;

/// 超过该间隔视为断线、冻结或重连，重置锚点以防跨间隔产生虚假冲量。
const MAX_SAMPLE_GAP_MS: u64 = MOST_LAG as u64;

/// 单辆镜像载具的权威参考系采样状态。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MirrorMotion {
    anchor: FrameAnchor,
    last_ms: Option<u64>,
    sample: Option<FrameSample>,
}

impl MirrorMotion {
    /// 空锚点（首次接收或重置后加速度为零）。
    pub(crate) const fn new() -> Self {
        Self {
            anchor: FrameAnchor::new(),
            last_ms: None,
            sample: None,
        }
    }

    /// 清空锚点与缓存样本，下次有效帧按首次采样处理。
    pub(crate) fn reset(&mut self) {
        self.anchor.reset();
        self.last_ms = None;
        self.sample = None;
    }

    /// 最近一次由权威帧生成的参考系样本。
    pub(crate) fn sample(&self) -> Option<FrameSample> {
        self.sample
    }

    /// 记录服务端权威 `(time_ms, pose)` 并更新参考系样本。
    pub(crate) fn record(&mut self, time_ms: u64, pose: Pose, gravity_outer: [f64; 3]) {
        if let Some(prev_ms) = self.last_ms {
            if time_ms == prev_ms {
                return;
            }
            if time_ms < prev_ms || time_ms - prev_ms > MAX_SAMPLE_GAP_MS {
                self.anchor.reset();
            }
        }
        match self.anchor.sample(time_ms, pose, gravity_outer) {
            Ok(sample) => {
                self.last_ms = Some(time_ms);
                self.sample = Some(sample);
            }
            Err(_) => self.reset(),
        }
    }
}

/// 将服务端权威姿态写入镜像载具的采样锚点。
pub(super) fn apply_motion(fleet: &mut Fleet, key: SpaceKey, time_ms: u64, pose: Pose) {
    let g = fleet.physics.gravity_sample(pose.at, time_ms).accel;
    if let Some(berth) = fleet.berths.get_mut(&key) {
        if let State::Mirrored(_, spin) = &mut berth.state {
            spin.motion.record(time_ms, pose, g);
        }
    }
}
