//! 世界掉落物运行时系统：物理沉降、堆叠合并、玩家拾取与拾取事件。
use mw_runtime::Coord;

use crate::events::DropEvents;
use crate::motion::SimGate;
use crate::space::SpaceResolver;
use crate::{codec, commands, DropCollected, DropLocation, DropView, DropsSnapshot, DROPS_ID};
use mw_drops::{Drops, Field};
use mw_items::ItemRegistry;
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 管理世界掉落物重力沉降、同种合并与玩家靠近拾取的运行时系统。
pub struct DropsSystem {
    pub(crate) now_ms: u64,
    pub(crate) fixed: bool,
    pub(crate) ground_y: Coord,
    pub(crate) max_stack: u32,
    pub(crate) total_spawned: u64,
    pub(crate) total_picked: u64,
    pub(crate) dirty: bool,
    pub(crate) drops: Drops,
    pub(crate) queued: Vec<DropCollected>,
    pub(crate) events: DropEvents,
    pub(crate) items: Option<Arc<ItemRegistry>>,
    pub(crate) field: Option<Arc<dyn Field + Send + Sync>>,
    pub(crate) space_resolver: Option<Arc<dyn SpaceResolver>>,
    pub(crate) sim_gate: Option<SimGate>,
    pub(crate) rev: u64,
}

impl Default for DropsSystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl DropsSystem {
    /// 构造默认地面高度 `0`、默认最大堆叠 `64` 的空掉落物系统。
    pub fn empty() -> Self {
        Self {
            now_ms: 0,
            fixed: false,
            ground_y: 0,
            max_stack: 64,
            total_spawned: 0,
            total_picked: 0,
            dirty: false,
            drops: Drops::new(),
            queued: Vec::new(),
            events: DropEvents::default(),
            items: None,
            field: None,
            space_resolver: None,
            sim_gate: None,
            rev: 0,
        }
    }

    /// 构造指定地面格坐标与最大堆叠上限的空掉落物系统。
    pub fn with_ground(ground_y: Coord, max_stack: u32) -> Result<Self, &'static str> {
        if max_stack == 0 {
            return Err("max_stack must be > 0");
        }
        Ok(Self {
            ground_y,
            max_stack,
            ..Self::empty()
        })
    }

    pub(crate) fn item_sum(&self) -> u64 {
        self.drops.iter().map(|d| u64::from(d.count)).sum()
    }

    pub(crate) fn outer_dim(&self) -> Option<String> {
        self.space_resolver
            .as_ref()
            .and_then(|r| r.world_dim())
            .filter(|d| !d.is_empty() && d != mw_drops::DEFAULT_DIM)
    }

    pub(crate) fn outer_location(&self) -> Option<DropLocation> {
        self.outer_dim()
            .map(|d| DropLocation::with_frame(d, None, mw_drops::DEFAULT_FRAME))
    }

    /// 读取无 `locs` 表的旧存档（v1/v4）时，将额外维度内的缺省堆规范化到本维度外层空间。
    pub(crate) fn normalize_legacy_locs(&mut self) {
        let Some(loc) = self.outer_location() else {
            return;
        };
        let ids: Vec<u64> = self.drops.iter().map(|d| d.id).collect();
        for id in ids {
            self.drops.set_location(id, loc.clone());
        }
    }

    /// 将掉落物推进到当前游戏毫秒（可位于两个世界刻中间）。不推进其他系统。
    pub fn sample_now(world: &mut mw_runtime::World) -> Result<(), mw_runtime::CommandError> {
        let Some((_, snap)) = world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return Ok(());
        };
        if snap.drop_count == 0 || snap.now_ms >= world.now_ms() {
            return Ok(());
        }
        world.install_host_result(DROPS_ID, vec![0]).map(|_| ())
    }

    /// 独立服重放交接前补一刻物理。保持世界钟不动，也不重发已消费的通知。
    pub fn replay_physics_tick(
        world: &mut mw_runtime::World,
        from_ms: u64,
        to_ms: u64,
    ) -> Result<(), mw_runtime::CommandError> {
        let mut payload = vec![0];
        payload.extend_from_slice(&from_ms.to_le_bytes());
        payload.extend_from_slice(&to_ms.to_le_bytes());
        world.install_host_result(DROPS_ID, payload).map(|_| ())
    }

    fn wake(&self) -> Wake {
        if !self.drops.is_empty() || !self.queued.is_empty() || self.dirty {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for DropsSystem {
    type Snapshot = DropsSnapshot;

    fn name(&self) -> &'static str {
        DROPS_ID
    }

    fn writes(&self) -> &[&'static str] {
        &["base:item_drop"]
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        self.wake()
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let moving = !self.drops.is_empty();
        let now = ctx.now_ms();
        self.motion(self.now_ms, now);
        self.now_ms = now;
        self.events.prune(now);
        for ev in self.queued.drain(..) {
            ctx.emit(ev);
        }
        if self.dirty || moving {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn version(&self) -> u32 {
        if self.items.is_some() {
            if self.has_non_overworld_locs() {
                codec::KEYED_LOC_VERSION
            } else {
                codec::KEYED_VERSION
            }
        } else {
            1
        }
    }

    fn preflight_command(&self, player: u64, _now_ms: u64, payload: &[u8]) -> Result<(), String> {
        if player == 0 && payload.first() == Some(&0) {
            return Ok(());
        }
        commands::preflight_cmd(self, payload)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let out = commands::exec_cmd(self, now_ms, payload)?;
        self.rev += 1;
        Ok(out)
    }

    /// 载荷以差量版本号 `0x02` 开头时是 [`crate::DropsStage`] 的编码，由编排层核对后提交，
    /// 回执输出是新的域修订（u64 小端）；否则按旧文本命令处理。
    fn command_as(&mut self, player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        // 仅宿主零号写者可提交物理采样和重放。网络命令只接受动作或文本。
        if player == 0 && payload.first() == Some(&0) {
            if payload.len() == 1 && self.fixed && self.now_ms < now_ms {
                self.motion(self.now_ms, now_ms);
            } else {
                // 重放按修订数切分时间段，掉落物可能比现场早一步消失；空场上的步什么也不动。
                if payload.len() != 17 {
                    return Err("掉落物物理步非法".into());
                }
                let from = u64::from_le_bytes(payload[1..9].try_into().unwrap());
                let to = u64::from_le_bytes(payload[9..].try_into().unwrap());
                if to <= from {
                    return Err("掉落物物理步非法".into());
                }
                self.motion(from, to);
                self.queued.clear();
                self.dirty = false;
            }
            self.now_ms = now_ms;
            return Ok(Vec::new());
        }
        if payload.first() != Some(&crate::stage::VERSION) {
            return self.command(now_ms, payload);
        }
        let stage = <crate::DropsStage as mw_runtime::action::Stage>::decode(payload)?;
        commands::check_stage(self, &stage)?;
        crate::commit_as(self, player, stage, now_ms);
        Ok(self.rev.to_le_bytes().to_vec())
    }

    fn snapshot(&self) -> DropsSnapshot {
        let mut drops: Vec<DropView> = self
            .drops
            .iter()
            .map(|d| {
                let m = self.drops.motion_state(d.id);
                DropView {
                    id: d.id,
                    pos: d.pos,
                    vel: d.vel,
                    item: d.item,
                    data: self.drops.data_of(d.id),
                    count: d.count,
                    age: d.age,
                    delay: d.delay,
                    flags: m.flags,
                    impact_speed: m.impact_speed,
                }
            })
            .collect();
        drops.sort_by_key(|d| d.id);
        let locs: BTreeMap<u64, DropLocation> = drops
            .iter()
            .filter(|d| !self.drops.is_overworld(d.id))
            .map(|d| (d.id, self.drops.location_of(d.id)))
            .collect();
        DropsSnapshot {
            now_ms: self.now_ms,
            drop_count: drops.len(),
            total_spawned: self.total_spawned,
            total_picked: self.total_picked,
            drops,
            locs,
            event_seq: self.events.seq(),
            recent_collected: self.events.recent_collected(self.now_ms),
            recent_merged: self.events.recent_merged(self.now_ms),
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self, version, bytes)
    }
}
