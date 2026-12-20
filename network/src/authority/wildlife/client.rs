//! 一条会话一次请求。先整包校验，再按区块暂存或安装。撤权清掉驻留和未完成分页。
use super::{super::LiveClient, pages, wire::*};
use crate::{
    limits::REQUEST_DEADLINE,
    sync::{PartMirror, PartStage, PartTracked, MAX_REPLY_BYTES},
    Mode,
};
use anyhow::{ensure, Context, Result};
use mw_wire::EnvironmentSync;
use mw_world::{environment::Environment, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};
use tokio::{io::AsyncReadExt, time::timeout};

/// 已验证的可见生物，不对外暴露会话槽位。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildActor {
    /// 生物编号。
    pub id: u64,
    /// 稳定种类名称。
    pub kind: String,
    /// 毫米坐标。
    pub pos_mm: [i32; 3],
    /// 毫米每秒速度。
    pub vel_mm_s: [i32; 3],
    /// 毫度朝向。
    pub yaw_mdeg: i32,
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
    /// 已收齐的生物。
    pub actors: Vec<WildActor>,
}

/// 单一入场的增量基线。断线或切换世界时丢弃。
#[derive(Default)]
pub struct WildlifeClient {
    mirror: PartMirror,
    cursors: BTreeMap<ChunkPos, Cursor>,
    names: Vec<String>,
    env: Option<EnvironmentSync>,
    serial: u64,
    applied: u64,
}

impl WildlifeClient {
    /// 丢弃已经离开视野的区块和续页状态。
    pub fn retain(&mut self, positions: &BTreeSet<ChunkPos>) {
        let gone: Vec<_> = self
            .cursors
            .keys()
            .filter(|p| !positions.contains(p))
            .copied()
            .collect();
        for pos in gone {
            self.forget(pos);
        }
    }

    /// 撤销指定区块，仅移除仍然属于该区块的驻留。
    pub fn forget(&mut self, pos: ChunkPos) {
        self.cursors.remove(&pos);
        // 本地移出视野不撤销服务端授权，再次进入可以按相同代次读全量。
        self.mirror.no_access(pos, 0);
    }

    /// 返回合并所有当前订阅的视图。第一次收到环境之前没有视图。
    pub fn view(&self) -> Option<WildlifeView> {
        let env = self.env.as_ref()?;
        Some(WildlifeView {
            serial: self.applied,
            revision: env.revision,
            env: env.env.clone(),
            actors: self
                .mirror
                .iter()
                .map(|(&id, t)| WildActor {
                    id,
                    kind: self.names[t.kind_slot as usize].clone(),
                    pos_mm: t.pose.pos_mm,
                    vel_mm_s: t.pose.vel_mm_s,
                    yaw_mdeg: t.pose.yaw_mdeg,
                })
                .collect(),
        })
    }

    pub(super) fn query(&mut self, ticket: [u8; 32], positions: &[ChunkPos]) -> Result<Query> {
        ensure!(
            positions.len() <= LIMIT
                && positions.iter().collect::<BTreeSet<_>>().len() == positions.len(),
            "invalid wildlife interest"
        );
        self.serial = self
            .serial
            .checked_add(1)
            .context("request sequence exhausted")?;
        Ok(Query {
            ticket,
            seq: self.serial,
            chunks: positions
                .iter()
                .map(|&pos| (pos, self.cursors.get(&pos).copied().unwrap_or_default()))
                .collect(),
        })
    }

    pub(super) fn apply(&mut self, q: &Query, raw: &[u8]) -> Result<Vec<ChunkPos>> {
        if q.seq <= self.applied {
            return Ok(vec![]);
        }
        let reply = Reply::decode(q, raw)?;
        ensure!(reply.names.starts_with(&self.names), "actor table changed");
        let mut pending: usize = self.cursors.values().map(|c| c.offset as usize).sum();
        for ((pos, old), p) in q.chunks.iter().zip(&reply.parts) {
            ensure!(
                *old == self.cursors.get(pos).copied().unwrap_or_default(),
                "obsolete actor query"
            );
            let c = p.cursor;
            if matches!(p.status, DENIED | RESTART | DEFERRED) {
                ensure!(c.sub == old.sub, "wrong subscription");
                continue;
            }
            ensure!(
                c.sub != 0 && (old.sub == 0 || c.sub == old.sub),
                "subscription mismatch"
            );
            ensure!(
                (p.status == PARTIAL) == (c.token != 0 && c.offset != 0),
                "invalid page"
            );
            match p.status {
                CURRENT => ensure!(*old == c, "wrong unchanged baseline"),
                DELTA => ensure!(
                    c.epoch == old.epoch
                        && c.rev > old.rev
                        && c.sub == old.sub
                        && old.token == 0
                        && p.events.windows(2).all(|w| w[0].seq <= w[1].seq)
                        && p.events.chunk_by(|a, b| a.seq == b.seq).count() as u64
                            == c.rev - old.rev,
                    "wrong delta baseline"
                ),
                SNAPSHOT | PARTIAL => {
                    if old.token != 0 {
                        ensure!(
                            c.epoch == old.epoch && c.rev == old.rev && old.offset != 0,
                            "snapshot changed"
                        );
                    }
                    if p.status == PARTIAL {
                        ensure!(
                            (old.token == 0 || old.token == c.token)
                                && c.offset as usize == old.offset as usize + p.events.len(),
                            "wrong page offset"
                        );
                        pending += p.events.len();
                        ensure!(
                            pending <= (32 << 20) / std::mem::size_of::<(u64, PartTracked)>(),
                            "too much pending wildlife"
                        );
                    }
                }
                _ => unreachable!(),
            }
        }
        self.names = reply.names;
        self.applied = q.seq;
        if self
            .env
            .as_ref()
            .is_none_or(|e| e.revision < reply.env.revision)
        {
            self.env = Some(reply.env);
        }
        let mut denied = Vec::new();
        for (p, (_, old)) in reply.parts.into_iter().zip(&q.chunks) {
            let pos = p.pos;
            let c = p.cursor;
            match p.status {
                DENIED => {
                    self.cursors.remove(&pos);
                    self.mirror.no_access(pos, old.sub);
                    denied.push(pos);
                }
                RESTART => {
                    self.cursors.remove(&pos);
                    self.mirror.abandon_snapshot(pos);
                }
                DEFERRED | CURRENT => {}
                PARTIAL | SNAPSHOT => {
                    if old.token == 0 && !self.mirror.begin_snapshot(pos, c.sub, c.epoch, c.rev) {
                        continue;
                    }
                    let page: Vec<_> = p.events.iter().map(pages::tracked).collect();
                    ensure!(
                        self.mirror
                            .stage_page(pos, c.sub, old.offset as usize, &page)
                            == PartStage::Ok,
                        "obsolete page"
                    );
                    if p.status == SNAPSHOT {
                        ensure!(
                            self.mirror.install_snapshot(pos, c.sub),
                            "obsolete snapshot"
                        );
                    }
                    self.cursors.insert(pos, c);
                }
                DELTA => {
                    for (i, frame) in p.events.chunk_by(|a, b| a.seq == b.seq).enumerate() {
                        ensure!(
                            self.mirror.apply_frame(
                                pos,
                                c.sub,
                                c.epoch,
                                old.rev + i as u64 + 1,
                                frame
                            ),
                            "actor delta gap"
                        );
                    }
                    self.cursors.insert(pos, c);
                }
                _ => unreachable!(),
            }
        }
        Ok(denied)
    }
}

impl LiveClient {
    /// 按授权区块拉取 MWA2 生物增量及完整环境，返回被拒绝的区块。最多 64 块。
    pub async fn fetch_wildlife(
        &self,
        mode: Mode,
        client: &mut WildlifeClient,
        positions: &[ChunkPos],
    ) -> Result<Vec<ChunkPos>> {
        let q = client.query(self.ticket, positions)?;
        let (_, reply) = self.session.request(mode, &q.encode()).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply
                .take(MAX_REPLY_BYTES as u64 + 1)
                .read_to_end(&mut bytes),
        )
        .await
        .context("MWA2 timeout")??;
        client.apply(&q, &bytes)
    }
}
