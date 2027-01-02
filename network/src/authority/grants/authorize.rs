//! 从 `grants` 拆出：`authorize`、`authorize_cmd`、`may_edit` 等。

use super::*;

impl AuthorityGrants {
    /// 只读远景沿用区域与显式撤权，不要求实体区块进入近景加载窗口。
    pub(in crate::authority) fn far_visible(&self, player: PlayerId, chunks: &[ChunkPos]) -> bool {
        self.subscriptions.read().is_ok_and(|guard| {
            chunks.iter().all(|&pos| {
                self.ruled(player, pos, false)
                    && (guard.epoch(player, pos).is_none()
                        || matches!(guard.authorize(player, pos, 0), PartAccess::Granted(_)))
            })
        })
    }

    /// 校验明文票据、动态访问策略及指定区块访问权限。
    pub fn authorize(&self, ticket: &TicketDigest, pos: ChunkPos) -> Option<(PlayerId, u64)> {
        let (player, generation) = self.resolve_ticket(ticket)?;
        self.allowed(player, pos).then_some((player, generation))
    }

    /// 按命令种类鉴权：改区块的命令查该区块的订阅，只改自己背包的命令只验票据。
    pub fn authorize_cmd(
        &self,
        ticket: &TicketDigest,
        cmd: &super::super::AuthorityCommand,
    ) -> Option<(PlayerId, u64)> {
        match cmd.grant_chunk() {
            Some(pos) => self.authorize(ticket, pos),
            None => self.authorize_any(ticket),
        }
    }

    /// 玩家能否改这个区块：未被封禁、踢出或不在白名单，且在授权范围内。不看在线与订阅状态，
    /// 网页指令在玩家离线时也按它核对。
    pub(in super::super) fn may_edit(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.policy.check_allowed(player).is_ok() && self.granted(player, pos)
    }

    pub(super) fn granted(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.permits(player, pos, false)
    }

    pub(in crate::authority) fn allowed(&self, player: PlayerId, pos: ChunkPos) -> bool {
        self.subscription(player, pos).is_some()
    }

    /// 当前订阅代次。封禁、踢出冷却中或不在白名单的玩家没有任何订阅。
    pub(in super::super) fn subscription(&self, player: PlayerId, pos: ChunkPos) -> Option<u64> {
        if self.policy.check_allowed(player).is_err() || !self.granted(player, pos) {
            return None;
        }
        let offset = self.regions.offset(player, pos, self.exact(player, pos))?;
        let guard = self.subscriptions.read().ok()?;
        match guard.authorize(player, pos, 0) {
            PartAccess::Granted(epoch) => epoch.checked_add(offset),
            PartAccess::NoAccess if guard.epoch(player, pos).is_none() => offset.checked_add(1),
            PartAccess::NoAccess | PartAccess::Stale => None,
        }
    }

    /// 在既有授权范围内撤销或恢复访问。共享克隆同步生效，代次只在权限改变时递增。
    pub fn set_visible(&self, player: PlayerId, pos: ChunkPos, visible: bool) -> Result<u64> {
        ensure!(self.granted(player, pos), "outside grant");
        let offset = self
            .regions
            .offset(player, pos, self.exact(player, pos))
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

    /// 校验明文票据与动态访问策略，不限定具体区块。
    pub fn authorize_any(&self, ticket: &TicketDigest) -> Option<(PlayerId, u64)> {
        let (player, generation) = self.resolve_ticket(ticket)?;
        self.policy.check_allowed(player).ok()?;
        Some((player, generation))
    }

    /// 返回授权表覆盖的全部去重区块坐标。
    pub fn positions(&self) -> BTreeSet<ChunkPos> {
        let open = self.open.iter().flat_map(|o| o.spawn.iter().copied());
        self.visible
            .iter()
            .map(|&(_, pos)| pos)
            .chain(open)
            .collect()
    }
}
