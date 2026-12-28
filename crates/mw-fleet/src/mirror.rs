//! 联机时客户端手里的车队：别人开的照服务端的姿态摆，自己开的那辆先在本机走（见 [`crate::lead`]）。
//!
//! 服务端每秒约二十次给出姿态。画面落后一小段时间，在收到的两份之间过渡，
//! 所以网络忽快忽慢时车也走得平稳。
mod blocks;
mod loading;
mod motion;
mod telemetry;

pub(crate) use motion::MirrorMotion;

use crate::catalog::Catalog;
use crate::fleet::{Fleet, State};
use crate::ground::{footprint, seen_pos};
use crate::guess::Guess;
use crate::helm::{HelmAsk, HelmTell};
use crate::lead::{Fix, Lead, Scene};
use crate::seen::{VehicleAsk, VehicleFrame};
use crate::slip::Slip;
use blocks::{at, step_at};
use loading::Loading;
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Cell3, Controls, Part};
use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
mod drive;

/// 画面最少落后多少毫秒。
const LEAST_LAG: f64 = 80.0;
/// 网络再慢，也不落后更多。
const MOST_LAG: f64 = 500.0;
/// 差了这么多毫秒就直接跳过去，不慢慢追。
const JUMP: f64 = 1000.0;
/// 新的一份迟迟不来时，照原来的速度最多再走多少毫秒。
pub(super) const COAST: f64 = 150.0;
/// 每辆留多少份姿态。
const KEEP: usize = 16;
/// 前轮打满时的转角，弧度。
const LOCK: f32 = 0.6;

/// 镜像里会转的部件怎么转。
pub(crate) struct Spin {
    /// 车轮和桨，物理坐标。
    pub parts: Vec<(Cell3, Part)>,
    pub controls: Controls,
    pub roll: f32,
    pub steer: f32,
    /// 服务端最近下发的权威遥测与五大物理中心快照。
    pub telemetry: Option<crate::telemetry::TelemetryView>,
    /// 服务端权威物理步采样锚点与最新参考系样本（严禁从插值姿态求导）。
    pub motion: Box<MirrorMotion>,
}

struct Track {
    revision: u64,
    samples: VecDeque<(f64, Pose)>,
    /// 画面和真实位置还差多少，正在抹平。
    slip: Slip,
    /// 上一帧摆在哪，是不是本机算的。
    last: Option<(bool, Pose)>,
}

/// 按服务端的说法摆放载具，每个维度一份。
#[derive(Default)]
pub struct Playback {
    tracks: BTreeMap<SpaceKey, Track>,
    /// 最近一份的时刻，和一般隔多久来一份。
    pub(crate) latest: f64,
    gap: f64,
    /// 画面走到哪一刻。
    clock: Option<f64>,
    /// 本机先画出来、还没有结果的改动。
    pub(crate) guesses: Vec<Guess>,
    /// 整船方块还在分段收的。
    loading: BTreeMap<SpaceKey, Loading>,
    lead: Option<Lead>,
}

impl Playback {
    /// 手里有哪些载具，各是第几次修订。问服务端时带上，没变的就不用再传方块。
    #[must_use]
    pub fn known(&self) -> Vec<(u32, u64)> {
        let each = self.tracks.iter();
        each.map(|(k, t)| (k.0, t.revision)).collect()
    }

    /// 问服务端时带的全部：手里的版本，和整船收到哪了。
    #[must_use]
    pub fn ask(&self) -> VehicleAsk {
        let loading = self.loading.iter().map(|(k, l)| l.ask(*k)).collect();
        VehicleAsk {
            known: self.known(),
            loading,
        }
    }

    /// 全部忘掉，连同车队和空间里的那些。断线和换维度时用。
    pub fn clear(&mut self, fleet: &mut Fleet, spaces: &mut Spaces) {
        self.unguess(spaces);
        for key in std::mem::take(&mut self.tracks).into_keys() {
            fleet.berths.remove(&key);
            fleet.on_armor_gone(key);
            spaces.remove(key);
        }
        *self = Self::default();
    }

    /// 收下一份。`lookup` 按名字找方块，不认识的当空气。
    ///
    /// 返回世界里可能刚被搬走或放回方块的区块，宿主应尽快重新取一遍。
    pub fn take(
        &mut self,
        fleet: &mut Fleet,
        spaces: &mut Spaces,
        catalog: &Catalog,
        frame: &VehicleFrame,
        lookup: &dyn Fn(&str) -> Option<BlockId>,
    ) -> BTreeSet<ChunkPos> {
        let mut stirred = BTreeSet::new();
        let now = frame.now_ms as f64;
        // 服务器重开或读旧档，时间会倒退。
        if now + JUMP < self.latest {
            self.clear(fleet, spaces);
        }
        if now < self.latest {
            return stirred;
        }
        let was_empty = self.tracks.is_empty();
        if was_empty || frame.vehicles.is_empty() {
            // 空闲态长间隔（如 250 ms）或刚从空闲恢复时不计入活跃帧间隔，
            // 防止新出现的短距无核心下落体继承高滞后导致画面停滞闪现。
            self.gap = 0.0;
            if was_empty {
                self.clock = None;
            }
        } else if self.latest > 0.0 && now > self.latest {
            let gap = (now - self.latest).min(MOST_LAG);
            self.gap += (gap - self.gap) * if gap > self.gap { 0.5 } else { 0.05 };
        }
        self.latest = now;
        let here: BTreeSet<SpaceKey> = frame.vehicles.iter().map(|v| SpaceKey(v.key)).collect();
        let gone: Vec<SpaceKey> = self.tracks.keys().copied().collect();
        for key in gone.into_iter().filter(|k| !here.contains(k)) {
            self.tracks.remove(&key);
            self.lead.take_if(|l| l.key == key);
            fleet.on_armor_gone(key);
            spaces.remove(key);
            if let Some(b) = fleet.berths.remove(&key) {
                stirred.extend(footprint(&b.before, b.bounds));
            }
        }
        self.loading.retain(|key, _| here.contains(key));
        for v in &frame.vehicles {
            let key = SpaceKey(v.key);
            if let Some(revision) = self.receive(fleet, spaces, catalog, v, lookup) {
                let track = self.tracks.entry(key).or_insert_with(|| Track {
                    revision,
                    samples: VecDeque::new(),
                    slip: Slip::default(),
                    last: None,
                });
                track.revision = revision;
                if track.samples.is_empty() {
                    let b = fleet.berths.get(&key).map(|b| b.bounds);
                    stirred.extend(b.into_iter().flat_map(|b| footprint(&v.pose, b)));
                }
            }
            // 方块还没到的先不摆。
            let Some(track) = self.tracks.get_mut(&key) else {
                continue;
            };
            if let Some(lead) = self.lead.as_mut().filter(|l| l.key == key) {
                lead.trust(step_at(now), v.pose);
            }
            if track.samples.back().is_none_or(|(at, _)| *at < now) {
                track.samples.push_back((now, v.pose));
            }
            while track.samples.len() > KEEP {
                track.samples.pop_front();
            }
            if let Some(b) = fleet.berths.get_mut(&key) {
                b.core = v.core.map(seen_pos);
                if let State::Mirrored(_, spin) = &mut b.state {
                    let [throttle, steer, lift] = v.levers;
                    spin.controls = Controls {
                        throttle,
                        steer,
                        lift,
                        brake: false,
                        manned: v.driver.is_some(),
                    };
                }
            }
            motion::apply_motion(fleet, key, frame.now_ms, v.pose);
            telemetry::apply_telemetry(fleet, key, v);
        }
        let armor_budget = mw_armor::ArmorBudgetConfig::default();
        for delta in &frame.armor_deltas {
            let _ = fleet.apply_armor_delta_view(delta, &armor_budget);
        }
        self.expire(spaces);
        stirred
    }
}
