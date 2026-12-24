//! 生物使用主线分区同步，环境独立读取。先处理生物撤权，即使环境读取失败也不会恢复旧镜像。
use super::wire::LIMIT;
use crate::sync::{PartClient, PartRequest};
use anyhow::{anyhow, ensure, Result};
use mw_wire::EnvironmentSync;
use mw_world::{environment::Environment, ChunkPos, Coord};
use std::collections::{BTreeMap, BTreeSet};

/// 已验证的可见生物，不对外暴露会话槽位。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildActor {
    /// 生物编号。
    pub id: u64,
    /// 稳定种类名称。
    pub kind: String,
    /// 毫米坐标。
    pub pos_mm: [Coord; 3],
    /// 毫米每秒速度。
    pub vel_mm_s: [i32; 3],
    /// 毫度朝向。
    pub yaw_mdeg: i32,
    /// 服务端维护的受伤序号，任何来源的伤害都会让它递增。
    pub hurt_seq: u16,
    /// 当前是否处于倒地姿态（例如被打倒下的工作犬）。
    pub down: bool,
}

/// 当前授权范围合并后的完整只读视图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildlifeView {
    /// 收包序号。
    pub serial: u64,
    /// 环境修订号。
    pub revision: u64,
    /// 权威环境。
    pub env: Environment,
    /// 昼夜是否停住。
    pub frozen: bool,
    /// 已收齐的生物。
    pub actors: Vec<WildActor>,
}

/// 单一入场的分区镜像和环境基线。断线或切换世界时丢弃。
pub struct WildlifeClient {
    parts: PartClient,
    interest: BTreeSet<ChunkPos>,
    env: Option<EnvironmentSync>,
    hurt_seqs: BTreeMap<u64, u16>,
    down_actors: BTreeSet<u64>,
    serial: u64,
    /// 有生物从旁边不见了的区块：多半是走进来了，要再问一次。
    astray: BTreeSet<ChunkPos>,
}

impl Default for WildlifeClient {
    fn default() -> Self {
        Self {
            // 本层只转发稳定名称，由展示端映射到实际装配的本地种类。
            parts: PartClient::new(&Default::default()),
            interest: BTreeSet::new(),
            env: None,
            hurt_seqs: BTreeMap::new(),
            down_actors: BTreeSet::new(),
            serial: 0,
            astray: BTreeSet::new(),
        }
    }
}

impl WildlifeClient {
    /// 丢弃已经离开视野的区块和续页状态。
    pub fn retain(&mut self, positions: &BTreeSet<ChunkPos>) {
        let gone: Vec<_> = self.interest.difference(positions).copied().collect();
        for pos in gone {
            self.forget(pos);
        }
    }

    /// 是否正在同步这个区块里的生物。
    pub fn holds(&self, pos: ChunkPos) -> bool {
        self.interest.contains(&pos)
    }

    /// 移除指定区块的驻留、未完成分页和在途请求，保留已经跨区的生物。
    pub fn forget(&mut self, pos: ChunkPos) {
        if self.interest.remove(&pos) {
            self.parts.leave(pos);
            let mirror = self.parts.mirror();
            self.hurt_seqs.retain(|id, _| mirror.get(*id).is_some());
            self.down_actors.retain(|id| mirror.get(*id).is_some());
            self.serial += 1;
        }
    }

    /// 合并当前可见生物。首次取得环境前没有视图，种类名称分批到达时只显示已知名称。
    pub fn view(&self) -> Option<WildlifeView> {
        let env = self.env.as_ref()?;
        let actors = self
            .parts
            .mirror()
            .iter()
            .filter_map(|(&id, t)| {
                Some(WildActor {
                    id,
                    kind: self.parts.kind_name(t.kind_slot)?.to_owned(),
                    pos_mm: t.pose.pos_mm,
                    vel_mm_s: t.pose.vel_mm_s,
                    yaw_mdeg: t.pose.yaw_mdeg,
                    hurt_seq: self.hurt_seqs.get(&id).copied().unwrap_or(0),
                    down: self.down_actors.contains(&id),
                })
            })
            .collect();
        Some(WildlifeView {
            serial: self.serial,
            revision: env.revision,
            env: env.env.clone(),
            frozen: env.frozen,
            actors,
        })
    }

    pub(in crate::authority) fn query(&mut self, positions: &[ChunkPos]) -> Result<PartRequest> {
        ensure!(
            positions.len() <= LIMIT
                && positions.iter().collect::<BTreeSet<_>>().len() == positions.len(),
            "invalid wildlife interest"
        );
        self.interest.extend(positions);
        for pos in positions {
            self.astray.remove(pos);
        }
        Ok(self.parts.request(positions))
    }

    pub(in crate::authority) fn apply(
        &mut self,
        req: &PartRequest,
        raw: &[u8],
    ) -> Result<Vec<ChunkPos>> {
        let report = self.parts.apply(req, raw)?;
        let homes: BTreeSet<_> = report.lost.iter().map(|&(_, home)| home).collect();
        for home in homes {
            if !report.no_access.contains(&home) {
                self.astray.extend(around(home));
            }
        }
        if !report.current.is_empty() || !report.more.is_empty() || !report.no_access.is_empty() {
            self.serial += 1;
        }
        Ok(report.no_access)
    }

    /// 上次问到时这个区块里有没有生物。
    pub fn occupied(&self, pos: ChunkPos) -> bool {
        self.parts.mirror().occupied(pos)
    }

    /// 生物越过区块边界时，旧区块先划掉它，新区块可能是在它走进来之前问的，或者这一轮没问到。
    /// 这里给出该马上补问的区块，至多一批；取走的不再给，剩下的留到下一轮。
    pub(super) fn take_astray(&mut self) -> Vec<ChunkPos> {
        self.astray.retain(|p| self.interest.contains(p));
        let now: Vec<_> = self.astray.iter().take(LIMIT).copied().collect();
        for pos in &now {
            self.astray.remove(pos);
        }
        now
    }

    pub(in crate::authority) fn apply_environment(&mut self, raw: &[u8]) -> Result<()> {
        let (_, env) = mw_wire::open_environment(raw)
            .map_err(|e| anyhow!("invalid environment frame: {e:?}"))?;
        if self
            .env
            .as_ref()
            .is_none_or(|old| old.revision < env.revision)
        {
            self.env = Some(env);
            self.serial += 1;
        }
        Ok(())
    }

    pub(super) fn apply_hurt_seqs(&mut self, raw: &[u8]) -> Result<()> {
        let entries = mw_wire::decode_actor_hurts(raw)
            .map_err(|e| anyhow!("invalid actor hurt frame: {e:?}"))?;
        let next: BTreeMap<u64, u16> = entries.into_iter().map(|e| (e.id, e.hurt_seq)).collect();
        if self.hurt_seqs != next {
            self.hurt_seqs = next;
            self.serial += 1;
        }
        Ok(())
    }

    pub(super) fn apply_down_actors(&mut self, raw: &[u8]) -> Result<()> {
        let ids = mw_wire::decode_actor_downs(raw)
            .map_err(|e| anyhow!("invalid actor down frame: {e:?}"))?;
        let next: BTreeSet<u64> = ids.into_iter().collect();
        if self.down_actors != next {
            self.down_actors = next;
            self.serial += 1;
        }
        Ok(())
    }
}

/// 一个区块和挨着它的二十六个。
fn around(c: ChunkPos) -> impl Iterator<Item = ChunkPos> {
    (0..27).map(move |i| {
        let step = |v: Coord, k: Coord| v.saturating_add(k - 1);
        ChunkPos::new(step(c.x, i % 3), step(c.y, i / 3 % 3), step(c.z, i / 9))
    })
}
