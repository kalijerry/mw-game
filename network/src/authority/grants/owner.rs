//! 只有房主一个人的授权：本机单人世界用，凭证是宿主每次开服随机生成的票据。
use super::*;
use crate::authority::BlastAccess;
use mw_accounts::{Accounts, AuthError, Request, Session};
use std::time::Duration;

/// 房主的玩家号。固定不变，存档里的背包和位置按它找。
pub const OWNER: PlayerId = PlayerId(1);

/// 房主认一张固定票据；其他人交给客人认证（没给就没人进得来）。
struct Owner {
    ticket: TicketDigest,
    name: String,
    guests: Option<Arc<dyn Accounts>>,
}

impl Accounts for Owner {
    fn authenticate(&self, request: &Request<'_>, now: Duration) -> Result<Session, AuthError> {
        match &self.guests {
            Some(guests) => guests.authenticate(request, now),
            None => Err(AuthError::Full),
        }
    }
    fn resolve(&self, token_sha256: &TicketDigest) -> Option<u64> {
        if *token_sha256 == self.ticket {
            return Some(OWNER.0);
        }
        let found = self.guests.as_ref()?.resolve(token_sha256);
        // 客人认证永远给不出房主。
        found.filter(|player| *player != OWNER.0)
    }
    fn is_member(&self, player: u64) -> bool {
        player == OWNER.0 || self.guests.as_ref().is_some_and(|g| g.is_member(player))
    }
    fn members(&self) -> Vec<u64> {
        let mut all = vec![OWNER.0];
        all.extend(self.guests.iter().flat_map(|g| g.members()));
        all
    }
    fn name_of(&self, player: u64) -> Option<String> {
        if player == OWNER.0 {
            return Some(self.name.clone());
        }
        self.guests.as_ref()?.name_of(player)
    }
}

impl AuthorityGrants {
    /// 只让持有 `ticket` 的房主（[`OWNER`]）进服，不受限速，可以用炸药。作弊开关先关着，
    /// 由宿主再用 [`Self::set_host`] 设成世界存的值；开着或在创造模式时能用作弊命令。
    /// `spawn` 是开服时挂载的出生区块，走出去后整个世界可读可改。
    pub fn for_owner(ticket: &[u8; 32], name: &str, spawn: BTreeSet<ChunkPos>) -> Result<Self> {
        Self::with_owner(ticket, name, spawn, None)
    }

    /// 同 [`Self::for_owner`]，另让 `guests` 认别的玩家。他们是普通玩家，
    /// 要不要放人进来由 `guests` 自己决定。
    pub fn for_host(
        ticket: &[u8; 32],
        name: &str,
        spawn: BTreeSet<ChunkPos>,
        guests: Arc<dyn Accounts>,
    ) -> Result<Self> {
        Self::with_owner(ticket, name, spawn, Some(guests))
    }

    fn with_owner(
        ticket: &[u8; 32],
        name: &str,
        spawn: BTreeSet<ChunkPos>,
        guests: Option<Arc<dyn Accounts>>,
    ) -> Result<Self> {
        let mut grants = Self::new();
        let owner = Owner {
            ticket: hash_ticket(ticket),
            name: name.to_owned(),
            guests,
        };
        grants.open_to(Arc::new(owner), spawn, [])?;
        grants.set_host(OWNER, false);
        grants.set_blast_access(BlastAccess::Everyone);
        Ok(grants)
    }

    /// 改房主给别人看的名字。
    pub fn rename_host(&self, name: &str) -> Result<()> {
        self.set_display_name(OWNER, name)
    }
}
