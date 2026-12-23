//! 附着空间（轨道大环、旋转居住舱、熔星炉环、方块载具）重力方块真实物理下落单机接线。
//!
//! 纯物理规则在 `mw-space-fall`，本模块只负责：
//! - 存档域 `space_fall` 的持久化读写与读档时钟对齐（无额外冲量）；
//! - 空间挖放、转速/重力变化通知与休眠唤醒；
//! - 120 Hz 真实参考系步进、落定回写、`Broken` 转空间掉落物与 `Exited` 移交 `Fleet::spawn_loose`；
//! - 经既有 `SpaceDraws` / `SpaceFrame { bend: None }` 零闪烁绘制。

mod draw;
mod handoff;
mod remote;
mod step;

use super::SpaceHost;
use crate::game::VoxelGame;
use mw_fleet::SpaceFallView;
use mw_save::StateStore;
use mw_scene::voxel::SpaceId;
use mw_space::Placed;
use mw_space_fall::{decode_v1, encode_v1, ExitedBody, FallingBody, SpaceFall};
use mw_space_store::{Space, SpaceKey, Spaces};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry, AIR};
use std::collections::{BTreeMap, BTreeSet};

/// 单机维度存档中附着空间重力方块状态的域名。
pub(super) const FALL_DOMAIN: &str = "space_fall";

/// 参考系状态签名：用于检测停转真空环启转、载具加速突变或维度重力切换，自动唤醒休眠方块。
#[derive(Clone, Copy, Debug, PartialEq)]
struct FrameSig {
    gravity: [f64; 3],
    linear: [f64; 3],
    spin: [f64; 3],
    spin_accel: [f64; 3],
}

impl FrameSig {
    fn from_sample(s: &mw_physics::FrameSample) -> Self {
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

/// 单个维度中全部附着空间的重力方块物理与渲染宿主。
#[derive(Default)]
pub(super) struct FallHost {
    pub(super) sim: SpaceFall,
    last_sig: BTreeMap<SpaceKey, FrameSig>,
    last_placed: BTreeMap<SpaceKey, Placed>,
    remote: remote::RemoteFall,
    painter: draw::FallPainter,
}

impl FallHost {
    /// 从存档状态域恢复空间下落体状态并把有效空间时钟对齐到 `now_ms`（不产生补帧冲量）。
    pub(super) fn open(
        store: &mut dyn StateStore,
        reg: &dyn BlockRegistry,
        spaces: &Spaces,
        now_ms: u64,
    ) -> Result<(Self, Vec<String>), String> {
        let Some(bytes) = store
            .read_state(FALL_DOMAIN)
            .map_err(|e| format!("存档里的空间下落体状态读不出：{e}"))?
        else {
            return Ok((Self::default(), Vec::new()));
        };
        let mut sim =
            decode_v1(&bytes, reg).map_err(|e| format!("存档里的空间下落体状态损坏：{e}"))?;
        let mut notices = Vec::new();
        let hosts: BTreeSet<SpaceKey> = sim.bodies().map(|b| b.host).collect();
        for host in hosts {
            if spaces.get(host).is_none() {
                let dropped = sim.remove_space(host, None);
                if !dropped.is_empty() {
                    notices.push(format!(
                        "附着空间 #{} 已缺失，清理了 {} 个滞留的空间下落体",
                        host.0,
                        dropped.len()
                    ));
                }
            } else {
                sim.reset_space_clock(host, now_ms);
            }
        }
        // 对仅有待查/休眠队列的现存空间同样对齐时钟。
        for (key, _) in spaces.iter() {
            if sim.pending_count(key) > 0 || sim.dormant_count(key) > 0 {
                sim.reset_space_clock(key, now_ms);
            }
        }
        Ok((
            Self {
                sim,
                last_sig: BTreeMap::new(),
                last_placed: BTreeMap::new(),
                remote: remote::RemoteFall::default(),
                painter: draw::FallPainter::default(),
            },
            notices,
        ))
    }

    /// 编码并写入维度存档域 `space_fall`。
    pub(super) fn save(
        &self,
        store: &mut dyn StateStore,
        reg: &dyn BlockRegistry,
    ) -> Result<(), String> {
        let bytes =
            encode_v1(&self.sim, reg).map_err(|e| format!("空间下落体状态编码失败：{e}"))?;
        store
            .write_state(FALL_DOMAIN, &bytes)
            .map_err(|e| format!("空间下落体状态写入失败：{e}"))
    }

    /// 通知空间内指定格发生变化（该格与 6 邻格入队）。
    pub(super) fn notify_changed(&mut self, host: SpaceKey, space: Option<&Space>, pos: BlockPos) {
        self.sim.notify_changed(host, space, pos);
    }

    /// 显式唤醒指定空间内的休眠重力方块。
    pub(super) fn wake_space(&mut self, host: SpaceKey) {
        self.sim.wake_space(host);
    }

    /// 唤醒全部已跟踪空间（例如维度重力表变更后）。
    pub(super) fn wake_all(&mut self, spaces: &Spaces) {
        for (key, _) in spaces.iter() {
            self.sim.wake_space(key);
        }
        self.last_sig.clear();
    }

    /// 宿主空间移除时撤出其全部活动下落体，并按最新已知姿态换算至外层世界。
    pub(super) fn remove_space(
        &mut self,
        host: SpaceKey,
        placed: Option<&Placed>,
    ) -> Vec<ExitedBody> {
        self.last_sig.remove(&host);
        let fallback = self.last_placed.remove(&host);
        self.sim.remove_space(host, placed.or(fallback.as_ref()))
    }

    /// 换维时撤下所有下落体渲染网格。
    pub(super) fn withdraw(&mut self) -> Vec<SpaceId> {
        self.remote.clear();
        self.painter.withdraw()
    }

    /// 吸收服务端 `MWU1` 下发的附着空间重力下落体快照。
    pub(super) fn apply_remote(&mut self, views: &[SpaceFallView], registry: &Registry) {
        self.remote.apply(views, registry);
    }

    /// 按客户端帧间隔平滑推进远端附着空间重力下落体插值位姿。
    pub(super) fn follow_remote(&mut self, dt: f32) {
        self.remote.follow(dt);
    }

    /// 断线或换维时清空远端附着空间重力下落体状态。
    pub(super) fn clear_remote(&mut self) {
        self.remote.clear();
    }

    pub(super) fn remote_bodies(&self) -> Vec<FallingBody> {
        self.remote.bodies()
    }

    /// 该空间是否还有未完成的下落体、待查格或休眠格。
    pub(super) fn has_work(&self, host: SpaceKey) -> bool {
        self.sim.pending_count(host) > 0
            || self.sim.dormant_count(host) > 0
            || self.sim.bodies_in(host).next().is_some()
    }
}

impl SpaceHost {
    /// 记录空间中一格变更以触发重力方块检查。
    pub(super) fn notify_fall_cell(&mut self, key: SpaceKey, pos: BlockPos) {
        let space = self.spaces.get(key);
        self.fall.notify_changed(key, space, pos);
    }
}

impl VoxelGame {
    /// 修改指定附着空间中的一格方块，并通知空间重力方块物理（载具同步重算质量与外形）。
    pub fn set_space_block(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        block: BlockId,
    ) -> Option<BlockId> {
        let old = self.dim.spaces.spaces.get_mut(key)?.set(at, block)?;
        if old != block {
            if !self.reweigh(key, at, old, None) {
                return None;
            }
            self.dim.spaces.notify_fall_cell(key, at);
            if block == AIR {
                self.dim.spaces.notify_fall_cell(key, at.offset([0, 1, 0]));
            }
        }
        Some(old)
    }

    /// 显式通知指定附着空间的重力方块物理重查某格及邻域。
    pub fn notify_space_changed(&mut self, key: SpaceKey, at: BlockPos) {
        self.dim.spaces.notify_fall_cell(key, at);
    }

    /// 查询指定附着空间当前活动中的重力下落体快照（按编号升序，单机与联机均可用）。
    #[must_use]
    pub fn space_falling_bodies(&self, key: SpaceKey) -> Vec<FallingBody> {
        if self.remote_life.is_some() {
            self.dim.spaces.fall.remote.bodies_in(key)
        } else {
            self.dim.spaces.fall.sim.bodies_in(key).cloned().collect()
        }
    }

    /// 当前活动维度所有附着空间中正在下落的重力方块总数（单机与联机均可用）。
    #[must_use]
    pub fn space_falling_count(&self) -> usize {
        if self.remote_life.is_some() {
            self.dim.spaces.fall.remote.len()
        } else {
            self.dim.spaces.fall.sim.body_count()
        }
    }
}
