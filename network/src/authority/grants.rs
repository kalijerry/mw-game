//! 实时权威服务端与场景同步共用的玩家票据授权表。

mod region;
use anyhow::{bail, ensure, Context, Result};
use aws_lc_rs::digest::{digest, SHA256};
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::{Arc, RwLock};

use crate::sync::{PartAccess, PartSubscriptions as Subscriptions};

/// 票据摘要类型（SHA-256）。
pub type TicketDigest = [u8; 32];

/// 计算原始 32 字节票据的 SHA-256 摘要，避免在授权表中明文保存票据。
pub fn hash_ticket(ticket: &TicketDigest) -> TicketDigest {
    digest(&SHA256, ticket)
        .as_ref()
        .try_into()
        .expect("SHA-256")
}

/// 维护玩家票据摘要、会话代次与可见/可操作区块集合的授权表。
#[derive(Clone, Debug, Default)]
pub struct AuthorityGrants {
    tickets: BTreeMap<TicketDigest, (PlayerId, u64)>,
    regions: region::Regions,
    names: BTreeMap<PlayerId, String>,
    commands: BTreeSet<(PlayerId, String)>,
    visible: BTreeSet<(PlayerId, ChunkPos)>,
    subscriptions: Arc<RwLock<Subscriptions>>,
}

impl AuthorityGrants {
    /// 创建空的授权表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一条玩家票据摘要及其可访问的区块坐标。
    pub fn grant(
        &mut self,
        ticket_sha256: TicketDigest,
        player: PlayerId,
        generation: u64,
        pos: ChunkPos,
    ) -> Result<()> {
        ensure!(
            player.0 != 0 && generation > 0 && ticket_sha256 != hash_ticket(&[0; 32]),
            "invalid grant"
        );
        let entry = (player, generation);
        ensure!(
            self.tickets
                .insert(ticket_sha256, entry)
                .is_none_or(|old| old == entry),
            "ambiguous player ticket"
        );
        self.visible.insert((player, pos));
        Ok(())
    }

    /// 从文本授权文件解析 `(初始修订号, AuthorityGrants)`。
    pub fn from_access_file(path: &Path) -> Result<(u64, Self)> {
        let text = fs::read_to_string(path)?;
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'));
        let version: u64 = lines
            .next()
            .and_then(|line| line.strip_prefix("revision "))
            .context("missing scene revision")?
            .parse()?;
        ensure!(version > 0, "invalid scene revision");
        let mut grants = Self::new();
        let mut players = BTreeMap::new();
        for line in lines {
            if let Some(line) = line.strip_prefix("name ") {
                let (id, name) = line.split_once(' ').context("expected player and name")?;
                let player = PlayerId(id.parse()?);
                ensure!(
                    !grants.names.contains_key(&player),
                    "duplicate player name entry"
                );
                grants.set_display_name(player, name)?;
                continue;
            }
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            if let ["region", args @ ..] = fields.as_slice() {
                grants.regions.add(args)?;
                continue;
            }
            if let ["allow", id, names] = fields.as_slice() {
                let player = PlayerId(id.parse()?);
                for name in names.split(',') {
                    ensure!(
                        matches!(name, "setblock" | "tp" | "weather" | "time" | "give"),
                        "invalid command permission"
                    );
                    grants.commands.insert((player, name.to_owned()));
                }
                continue;
            }
            let &[token, id, generation, x, y, z] = fields.as_slice() else {
                bail!("expected ticket SHA-256, player, generation and three chunk coordinates");
            };
            ensure!(
                token.len() == 64 && token.is_ascii(),
                "invalid ticket digest"
            );
            let mut key = [0u8; 32];
            for (i, byte) in key.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&token[i * 2..i * 2 + 2], 16)?;
            }
            let player = PlayerId(id.parse()?);
            let generation: u64 = generation.parse()?;
            ensure!(
                players.insert(player, key).is_none_or(|old| old == key),
                "ambiguous player ticket"
            );
            grants.grant(
                key,
                player,
                generation,
                ChunkPos::new(x.parse()?, y.parse()?, z.parse()?),
            )?;
        }
        ensure!(!grants.visible.is_empty(), "access list is empty");
        grants.regions.validate(&players)?;
        for (player, p) in &grants.visible {
            ensure!(
                grants.regions.permits(*player, *p, false, true),
                "spawn grant intersects denied region"
            );
        }
        ensure!(
            grants.commands.iter().all(|(p, _)| players.contains_key(p)),
            "unknown command player"
        );
        Ok((version, grants))
    }

    /// 登记仅供显示的姓名。不同玩家可以重名，不参与授权或去重。
    pub fn set_display_name(&mut self, player: PlayerId, name: &str) -> Result<()> {
        ensure!(
            player.0 != 0 && mw_wire::valid_player_name(name),
            "invalid display name"
        );
        self.names.insert(player, name.to_owned());
        Ok(())
    }

    pub(super) fn display_name(&self, player: PlayerId) -> String {
        self.names
            .get(&player)
            .cloned()
            .unwrap_or_else(|| format!("玩家 {}", player.0))
    }

    pub(super) fn still_visible(
        &self,
        digest: &TicketDigest,
        id: PlayerId,
        generation: u64,
        pos: ChunkPos,
    ) -> bool {
        self.tickets.get(digest) == Some(&(id, generation)) && self.allowed(id, pos)
    }

    /// 校验明文票据并检查其是否拥有指定区块的访问权限。
    pub fn authorize(&self, ticket: &TicketDigest, pos: ChunkPos) -> Option<(PlayerId, u64)> {
        let &(player, generation) = self.tickets.get(&hash_ticket(ticket))?;
        self.allowed(player, pos).then_some((player, generation))
    }

    fn granted(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.regions
            .permits(player, pos, false, self.visible.contains(&(player, pos)))
    }

    fn allowed(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.subscription(player, pos).is_some()
    }

    pub(super) fn subscription(&self, player: PlayerId, pos: ChunkPos) -> Option<u64> {
        if !self.granted(player, pos) {
            return None;
        }
        let offset = self
            .regions
            .offset(player, pos, self.visible.contains(&(player, pos)))?;
        let guard = self.subscriptions.read().ok()?;
        match guard.authorize(player, pos, 0) {
            PartAccess::Granted(epoch) => epoch.checked_add(offset),
            PartAccess::NoAccess if guard.epoch(player, pos).is_none() => offset.checked_add(1),
            PartAccess::NoAccess => None,
        }
    }

    /// 在既有授权范围内撤销或恢复访问。共享克隆同步生效，代次只在权限改变时递增。
    pub fn set_visible(&self, player: PlayerId, pos: ChunkPos, visible: bool) -> Result<u64> {
        ensure!(self.granted(player, pos), "outside grant");
        let offset = self
            .regions
            .offset(player, pos, self.visible.contains(&(player, pos)))
            .context("outside view")?;
        let mut guard = self
            .subscriptions
            .write()
            .map_err(|_| anyhow::anyhow!("subscription lock"))?;
        ensure!(
            guard.epoch(player, pos) != Some(u64::MAX),
            "subscription exhausted"
        );
        if visible || guard.epoch(player, pos).is_none() {
            guard.grant(player, pos);
        }
        if !visible {
            guard.revoke(player, pos);
        }
        guard
            .epoch(player, pos)
            .and_then(|e| e.checked_add(offset))
            .context("missing subscription")
    }

    /// 校验明文票据是否属于任意已登记的授权玩家，不限定具体区块。
    pub fn authorize_any(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        self.tickets.get(&hash_ticket(ticket)).copied()
    }

    pub(super) fn permits_command(&self, id: PlayerId, name: &str) -> bool {
        self.commands.contains(&(id, name.to_owned()))
    }
    /// 返回授权表覆盖的全部去重区块坐标。
    pub fn positions(&self) -> BTreeSet<ChunkPos> {
        self.visible.iter().map(|&(_, pos)| pos).collect()
    }
}
