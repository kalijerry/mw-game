//! 跨维度供料：胶囊在各维度的库网之间往返。
//!
//! 规则在 `mw_works::Trips`；这里替它找各维度的打包器和拆包器，把每一步的库网改动连同整份账
//! 写进同一条交接日志。账存在主维度的 `authority-supply` 域。

use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Result};
use mw_save::StateStore;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::{SupplyOp, VaultOp};
use mw_works::{Berth, Named, Stop, Trips, Yard};
use mw_worldgen::dimension::DimensionId;

#[cfg(test)]
mod tests;

/// 日志域名，也是存档域名。
pub(super) const DOMAIN: &str = "authority-supply";
/// 每颗胶囊送到时上报任务书。
const LANDED: &str = "supply:landed";

/// 全服的胶囊账。
#[derive(Default)]
pub(super) struct SupplyHost {
    pub(super) rev: u64,
    pub(super) trips: Trips,
    /// 本次开服之前已经走过的时间；世界时钟每次开服从零起。
    base_ms: u64,
    world_ms: u64,
    last_step: u64,
}

impl SupplyHost {
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut host = Self::default();
        if let Some(bytes) = store.read_state(DOMAIN)? {
            host.load(&bytes)?;
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没用过供料的服务器不多写一个域。
        if self.rev > 0 {
            store.write_state(DOMAIN, &self.encode(self.rev, &self.trips))?;
        }
        Ok(())
    }

    fn clock(&self) -> u64 {
        self.base_ms + self.world_ms
    }

    fn encode(&self, rev: u64, trips: &Trips) -> Vec<u8> {
        let mut out = rev.to_le_bytes().to_vec();
        out.extend(self.clock().to_le_bytes());
        out.extend(trips.encode());
        out
    }

    fn load(&mut self, bytes: &[u8]) -> Result<()> {
        ensure!(bytes.len() >= 16, "{DOMAIN} 记录截断了");
        let (head, trips) = bytes.split_at(16);
        let (rev, clock) = head.split_at(8);
        self.trips = Trips::decode(trips).map_err(|e| anyhow!("{DOMAIN}：{e}"))?;
        self.rev = u64::from_le_bytes(rev.try_into()?);
        self.base_ms = self.base_ms.max(u64::from_le_bytes(clock.try_into()?));
        Ok(())
    }
}

/// 重放日志里的整份账。
pub(super) fn redo(st: &mut AuthorityState, stage: &[u8], post_rev: u64) -> Result<()> {
    st.story.supply.load(stage)?;
    if st.story.supply.rev != post_rev {
        bail!("domain {DOMAIN} redone to revision {}", st.story.supply.rev);
    }
    Ok(())
}

struct Hands<'a> {
    st: &'a mut AuthorityState,
    /// 日志写不进去时记下来，这一秒剩下的都不做。
    failed: Option<anyhow::Error>,
}

impl Hands<'_> {
    fn at<R>(&mut self, dim: &str, f: impl FnOnce(&mut AuthorityState) -> R) -> Option<R> {
        let dim = DimensionId::parse(dim).ok()?;
        self.st.in_dim(&dim, f).ok()
    }

    fn write(&mut self, at: &Stop, op: SupplyOp, next: &Trips) -> bool {
        if self.failed.is_some() {
            return false;
        }
        let pos = [at.pos.x, at.pos.y, at.pos.z];
        let op = VaultOp::Supply(op);
        let vault = self.at(&at.dim, |st| {
            let part = st.vault_part(pos, &op)?;
            st.factory.as_mut()?.vault_apply(pos, &op).then_some(part)
        });
        let Some(vault) = vault.flatten() else {
            return false;
        };
        let host = &self.st.story.supply;
        let rev = host.rev + 1;
        let book = Part {
            name: DOMAIN.to_owned(),
            pre: host.rev,
            post: rev,
            stage: host.encode(rev, next),
        };
        let writer = PlayerId(super::writers::SUPPLY);
        let who = (writer, OpId(rev), host.world_ms, Digest(0));
        let none = mw_journal::Handoff::None;
        let logged = (self.st).log_parts(Ledger::Server, who, none, vec![vault, book], &[]);
        self.st.story.supply.rev = rev;
        // 库网已经动了，账也要跟上；日志的错交给调用方停服。
        self.failed = logged.err();
        true
    }
}

impl Yard for Hands<'_> {
    fn berths(&mut self) -> Vec<Berth> {
        let mut dims = vec![DimensionId::main()];
        dims.extend(self.st.extra_dims());
        let mut out = Vec::new();
        for dim in dims {
            let found = self.at(dim.as_str(), |st| {
                (st.factory.as_mut()).map_or_else(Vec::new, |f| f.supply_depots())
            });
            out.extend(found.into_iter().flatten().map(|d| Berth {
                at: Stop {
                    dim: dim.as_str().to_owned(),
                    pos: d.pos,
                },
                packer: d.packer,
                channel: d.channel,
                net: d.net,
                routed: d.routed,
                wants: d.wants,
            }));
        }
        out
    }

    fn spare(&mut self, at: &Stop, item: &str) -> u64 {
        let spare = self.at(&at.dim, |st| {
            Some(st.factory.as_mut()?.supply_spare(at.pos, item))
        });
        spare.flatten().unwrap_or(0)
    }

    fn step(&mut self, at: &Stop, take: Named, give: Named, next: &Trips) -> bool {
        let op = SupplyOp {
            take,
            give,
            asks: None,
        };
        self.write(at, op, next)
    }

    fn ask(&mut self, at: &Stop, goods: Named, now: &Trips) {
        let same = self.at(&at.dim, |st| {
            Some(st.factory.as_ref()?.supply_asked(at.pos, &goods))
        });
        if same.flatten() == Some(false) {
            let op = SupplyOp {
                asks: Some(goods),
                ..Default::default()
            };
            self.write(at, op, now);
        }
    }
}

impl AuthorityState {
    /// 每秒一次，停在主维度时调：收发各维度的胶囊。
    pub(super) fn step_supply(&mut self) -> Result<()> {
        self.story.supply.world_ms = self.world.now_ms();
        let now = self.story.supply.clock();
        let second = now / 1_000;
        if std::mem::replace(&mut self.story.supply.last_step, second) == second {
            return Ok(());
        }
        // 借出来推进：每一步还要读账的修订和时钟。
        let mut trips = std::mem::take(&mut self.story.supply.trips);
        let mut hands = Hands {
            st: self,
            failed: None,
        };
        let landed = trips.tick(now, &mut hands);
        let failed = hands.failed;
        self.story.supply.trips = trips;
        if let Some(e) = failed {
            return Err(e);
        }
        if landed > 0 {
            super::quest::watch::signal_online(self, LANDED, landed);
        }
        Ok(())
    }
}
