//! 服务端附着空间重力方块状态管理、参考系唤醒签名与 `space_fall` 状态域持久化。

use anyhow::{anyhow, Result};
use mw_physics::FrameSample;
use mw_save::StateStore;
use mw_space::Placed;
use mw_space_fall::{decode_v1, encode_v1, ExitedBody, FallingBody, SpaceFall};
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

/// 服务端维度存档中附着空间重力方块状态的域名（与单机保持一致）。
pub(super) const FALL_DOMAIN: &str = "space_fall";

/// 参考系状态签名：用于感知转速变化、载具急加速或维度重力切换并自动唤醒休眠方块。
#[derive(Clone, Copy, Debug, PartialEq)]
struct FrameSig {
    gravity: [f64; 3],
    linear: [f64; 3],
    spin: [f64; 3],
    spin_accel: [f64; 3],
}

impl FrameSig {
    fn from_sample(s: &FrameSample) -> Self {
        Self {
            gravity: s.gravity_local,
            linear: s.origin_accel_local,
            spin: s.spin_local,
            spin_accel: s.spin_accel_local,
        }
    }

    fn changed_from(self, prev: Self) -> bool {
        let diff = |a: [f64; 3], b: [f64; 3]| (0..3).any(|i| (a[i] - b[i]).abs() > 1e-3);
        diff(self.gravity, prev.gravity)
            || diff(self.linear, prev.linear)
            || diff(self.spin, prev.spin)
            || diff(self.spin_accel, prev.spin_accel)
    }
}

/// 单个维度中全部附着空间的权威重力方块模拟状态。
#[derive(Default)]
pub(in crate::authority) struct DeckFall {
    pub(super) sim: SpaceFall,
    last_sig: BTreeMap<SpaceKey, FrameSig>,
    last_placed: BTreeMap<SpaceKey, Placed>,
    /// 从存档加载后首次步进前须把已加载空间的 120 Hz 时钟对齐到 `world.now_ms()`，避免补帧假冲量。
    needs_clock_align: bool,
    /// 记录上次存盘时是否写入过非空状态，清空后仍写空 v1 避免旧记录复活。
    persisted: bool,
}

impl DeckFall {
    /// 从存档状态域恢复附着空间重力方块状态；缺失宿主空间的滞留下落体在加载时清理。
    pub(super) fn open(
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
        spaces: &Spaces,
    ) -> Result<Self> {
        let Some(bytes) = store.read_state(FALL_DOMAIN)? else {
            return Ok(Self::default());
        };
        let mut sim = decode_v1(&bytes, blocks).map_err(|e| anyhow!("{FALL_DOMAIN}: {e}"))?;
        let hosts: BTreeSet<SpaceKey> = sim.bodies().map(|b| b.host).collect();
        for host in hosts {
            if spaces.get(host).is_none() {
                let _ = sim.remove_space(host, None);
            }
        }
        Ok(Self {
            sim,
            last_sig: BTreeMap::new(),
            last_placed: BTreeMap::new(),
            needs_clock_align: true,
            persisted: true,
        })
    }

    /// 写入与区块同一批次的存档状态域 `space_fall`（包含活动下落体、待查队列与休眠队列）。
    pub(super) fn save(
        &mut self,
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
        spaces: &Spaces,
    ) -> Result<()> {
        let has_work = self.has_any_work(spaces);
        if !has_work && !self.persisted {
            return Ok(());
        }
        let bytes = encode_v1(&self.sim, blocks).map_err(|e| anyhow!("{FALL_DOMAIN}: {e}"))?;
        store.write_state(FALL_DOMAIN, &bytes)?;
        self.persisted = has_work;
        Ok(())
    }

    /// 读档后首次步进前把所有存在队列或活动体的空间时钟对齐到当前游戏时间。
    pub(super) fn align_clocks_if_needed(&mut self, spaces: &Spaces, now_ms: u64) {
        if !self.needs_clock_align {
            return;
        }
        self.needs_clock_align = false;
        let hosts: BTreeSet<SpaceKey> = self
            .sim
            .bodies()
            .map(|b| b.host)
            .chain(spaces.iter().map(|(k, _)| k))
            .collect();
        for host in hosts {
            if self.has_work(host) {
                self.sim.reset_space_clock(host, now_ms);
                if self.sim.dormant_count(host) > 0 {
                    self.sim.wake_space(host);
                }
            }
        }
    }

    /// 通知空间内指定格发生变化（该格与 6 邻格入队）。
    pub(super) fn notify_changed(&mut self, host: SpaceKey, space: Option<&Space>, pos: BlockPos) {
        self.sim.notify_changed(host, space, pos);
    }

    /// 显式唤醒指定空间内的全部休眠重力方块。
    pub(super) fn wake_space(&mut self, host: SpaceKey) {
        self.sim.wake_space(host);
    }

    /// 唤醒全部已跟踪空间（如维度统一重力表切换后）。
    pub(super) fn wake_all(&mut self, spaces: &Spaces) {
        for (key, _) in spaces.iter() {
            self.sim.wake_space(key);
        }
        self.last_sig.clear();
    }

    /// 记录指定空间的最新参考系签名；若相对上一拍发生显著变化返回 `true`。
    pub(super) fn observe_sig(&mut self, host: SpaceKey, sample: &FrameSample) -> bool {
        let sig = FrameSig::from_sample(sample);
        self.last_sig
            .insert(host, sig)
            .is_some_and(|prev| sig.changed_from(prev))
    }

    /// 记录指定空间最近一次真实物理步的 `Placed`，供宿主意外消失时兜底换算外层世界位姿与速度。
    pub(super) fn record_placed(&mut self, host: SpaceKey, placed: Placed) {
        self.last_placed.insert(host, placed);
    }

    /// 宿主空间被移除时撤出其全部活动下落体并换算至外层世界姿态与切向速度。
    pub(super) fn remove_space(
        &mut self,
        host: SpaceKey,
        placed: Option<&Placed>,
    ) -> Vec<ExitedBody> {
        self.last_sig.remove(&host);
        let fallback = self.last_placed.remove(&host);
        self.sim.remove_space(host, placed.or(fallback.as_ref()))
    }

    /// 当前维度任一空间是否存在活动下落体、待查队列或休眠记录。
    pub(super) fn has_any_work(&self, spaces: &Spaces) -> bool {
        self.sim.body_count() > 0 || spaces.iter().any(|(k, _)| self.has_work(k))
    }

    /// 指定空间是否存在待查队列、休眠记录或活动下落体。
    pub(super) fn has_work(&self, host: SpaceKey) -> bool {
        self.sim.pending_count(host) > 0
            || self.sim.dormant_count(host) > 0
            || self.sim.bodies().any(|b| b.host == host)
    }

    /// 遍历当前维度内全部活动附着空间下落体。
    pub(in crate::authority) fn bodies(&self) -> impl Iterator<Item = &FallingBody> {
        self.sim.bodies()
    }

    /// 当前维度内活动附着空间下落体总数。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn body_count(&self) -> usize {
        self.sim.body_count()
    }
}
