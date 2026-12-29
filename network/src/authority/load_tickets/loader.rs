//! 基础生存区块加载器注册表：纯底座可用，强制受世界与单玩家双重配额封顶约束。
//!
//! 全部坐标使用 64 位 [`Coord`]；不依赖任何可选玩法包。

use super::TicketHost;
use anyhow::{anyhow, ensure, Result};
use mw_coord::Coord;
use mw_world::{BlockPos, LoadTicket, TicketSource};
use std::collections::{BTreeMap, BTreeSet};

/// 基础生存区块加载器的配额与覆盖范围配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct BaseLoaderConfig {
    /// 每个加载器的水平半径（默认 `1`，即 `3×3` 区块）。
    pub(in crate::authority) radius_h: u8,
    /// 每个加载器的垂直半径（默认 `0`，即仅加载所在层）。
    pub(in crate::authority) radius_v: u8,
    /// 单维度全部基础加载器占用的最大去重区块数（默认 `64`）。
    pub(in crate::authority) max_world_chunks: usize,
    /// 单名玩家全部基础加载器占用的最大去重区块数（默认 `27`）。
    pub(in crate::authority) max_player_chunks: usize,
}

impl Default for BaseLoaderConfig {
    fn default() -> Self {
        Self {
            radius_h: 1,
            radius_v: 0,
            max_world_chunks: 64,
            max_player_chunks: 27,
        }
    }
}

/// 单台基础生存区块加载器记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) struct BaseLoaderEntry {
    /// 方块世界坐标（64 位 `Coord`）。
    pub(in crate::authority) pos: BlockPos,
    /// 放置者编号（非 `0`）。
    pub(in crate::authority) owner: u64,
    /// 当前是否处于启用状态。
    pub(in crate::authority) active: bool,
    /// 关联的加载票编号（受配额阻断或未启用时为 `None`）。
    pub(in crate::authority) ticket_id: Option<u64>,
}

const LOADER_MAGIC: &[u8; 4] = b"MCL1";
const LOADER_VERSION: u32 = 1;
const ENTRY_BYTES: usize = mw_coord::LEN * 3 + 8 + 1 + 8;

/// 单维度的基础生存区块加载器注册表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::authority) struct BaseChunkLoaders {
    cfg: BaseLoaderConfig,
    entries: BTreeMap<[Coord; 3], BaseLoaderEntry>,
}

impl BaseChunkLoaders {
    /// 按给定配额配置创建空注册表。
    pub(in crate::authority) fn with_config(cfg: BaseLoaderConfig) -> Self {
        Self {
            cfg,
            entries: BTreeMap::new(),
        }
    }

    /// 放置或登记一台基础加载器；超配额时拒绝并保持既有状态不变。
    pub(in crate::authority) fn place(
        &mut self,
        pos: BlockPos,
        owner: u64,
        now_ms: u64,
        active: bool,
        tickets: &mut TicketHost,
    ) -> Result<BaseLoaderEntry> {
        ensure!(owner != 0, "loader owner must be nonzero");
        let key = [pos.x, pos.y, pos.z];
        ensure!(!self.entries.contains_key(&key), "loader already exists");
        let ticket_id = if active {
            Some(self.issue_ticket(pos, owner, now_ms, tickets)?)
        } else {
            None
        };
        let entry = BaseLoaderEntry {
            pos,
            owner,
            active,
            ticket_id,
        };
        self.entries.insert(key, entry);
        Ok(entry)
    }

    /// 移除指定坐标的基础加载器并立即撤销其加载票。
    pub(in crate::authority) fn remove(
        &mut self,
        pos: BlockPos,
        tickets: &mut TicketHost,
    ) -> Option<BaseLoaderEntry> {
        let entry = self.entries.remove(&[pos.x, pos.y, pos.z])?;
        if let Some(id) = entry.ticket_id {
            tickets.remove(id);
        }
        Some(entry)
    }

    /// 切换指定加载器的启用状态并同步加载票。
    pub(in crate::authority) fn set_active(
        &mut self,
        pos: BlockPos,
        active: bool,
        now_ms: u64,
        tickets: &mut TicketHost,
    ) -> Result<Option<BaseLoaderEntry>> {
        let key = [pos.x, pos.y, pos.z];
        let Some(mut entry) = self.entries.get(&key).copied() else {
            return Ok(None);
        };
        if active && entry.ticket_id.is_none() {
            entry.ticket_id = Some(self.issue_ticket(entry.pos, entry.owner, now_ms, tickets)?);
        } else if !active {
            if let Some(id) = entry.ticket_id.take() {
                tickets.remove(id);
            }
        }
        entry.active = active;
        self.entries.insert(key, entry);
        Ok(Some(entry))
    }

    fn issue_ticket(
        &self,
        pos: BlockPos,
        owner: u64,
        now_ms: u64,
        tickets: &mut TicketHost,
    ) -> Result<u64> {
        let center = pos.chunk();
        let candidate = LoadTicket {
            id: 0,
            source: TicketSource::Internal,
            owner,
            center,
            radius_h: self.cfg.radius_h,
            radius_v: self.cfg.radius_v,
            expires_at_ms: None,
        };
        let extra = candidate.try_chunks()?;
        let (mut world_set, mut player_set) = (BTreeSet::new(), BTreeSet::new());
        for existing in self.entries.values() {
            let Some(tid) = existing.ticket_id else {
                continue;
            };
            let Some(t) = tickets.get(tid) else {
                continue;
            };
            let chunks = t.try_chunks()?;
            if existing.owner == owner {
                player_set.extend(chunks.iter().copied());
            }
            world_set.extend(chunks);
        }
        player_set.extend(extra.iter().copied());
        world_set.extend(extra);
        ensure!(
            player_set.len() <= self.cfg.max_player_chunks,
            "超过单玩家基础加载器配额上限（需要 {} 块，上限 {}）",
            player_set.len(),
            self.cfg.max_player_chunks
        );
        ensure!(
            world_set.len() <= self.cfg.max_world_chunks,
            "超过世界基础加载器配额上限（需要 {} 块，上限 {}）",
            world_set.len(),
            self.cfg.max_world_chunks
        );
        let t = tickets.add(
            TicketSource::Internal,
            owner,
            center,
            self.cfg.radius_h,
            self.cfg.radius_v,
            None,
            now_ms,
        )?;
        Ok(t.id)
    }

    /// 规范小端编码，供持久化。
    pub(in crate::authority) fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + self.entries.len() * ENTRY_BYTES);
        out.extend_from_slice(LOADER_MAGIC);
        out.extend_from_slice(&LOADER_VERSION.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for e in self.entries.values() {
            for v in [e.pos.x, e.pos.y, e.pos.z] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&e.owner.to_le_bytes());
            out.push(u8::from(e.active));
            out.extend_from_slice(&e.ticket_id.unwrap_or(0).to_le_bytes());
        }
        out
    }

    /// 解码并校验魔数、版本与尾字节。
    pub(in crate::authority) fn decode(bytes: &[u8], cfg: BaseLoaderConfig) -> Result<Self> {
        ensure!(bytes.len() >= 12, "truncated base loader data");
        ensure!(&bytes[0..4] == LOADER_MAGIC, "bad base loader magic");
        let ver = u32::from_le_bytes(bytes[4..8].try_into()?);
        ensure!(
            ver == LOADER_VERSION,
            "unsupported base loader version {ver}"
        );
        let count = u32::from_le_bytes(bytes[8..12].try_into()?) as usize;
        let expected = 12usize
            .checked_add(
                count
                    .checked_mul(ENTRY_BYTES)
                    .ok_or_else(|| anyhow!("overflow"))?,
            )
            .ok_or_else(|| anyhow!("overflow"))?;
        ensure!(bytes.len() == expected, "bad base loader byte length");
        let mut cur = 12usize;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let mut p = [0 as Coord; 3];
            for slot in &mut p {
                *slot = Coord::from_le_bytes(bytes[cur..cur + mw_coord::LEN].try_into()?);
                cur += mw_coord::LEN;
            }
            let owner = u64::from_le_bytes(bytes[cur..cur + 8].try_into()?);
            ensure!(owner != 0, "loader owner must be nonzero");
            cur += 8;
            let active = match bytes[cur] {
                0 => false,
                1 => true,
                other => return Err(anyhow!("bad base loader active flag {other}")),
            };
            cur += 1;
            let raw_tid = u64::from_le_bytes(bytes[cur..cur + 8].try_into()?);
            cur += 8;
            let pos = BlockPos::new(p[0], p[1], p[2]);
            ensure!(!entries.contains_key(&p), "duplicate loader coordinate");
            entries.insert(
                p,
                BaseLoaderEntry {
                    pos,
                    owner,
                    active,
                    ticket_id: (raw_tid != 0).then_some(raw_tid),
                },
            );
        }
        Ok(Self { cfg, entries })
    }
}
