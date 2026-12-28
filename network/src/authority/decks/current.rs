//! 载具和工厂之间的往来：充电口对上就把车和站台的电网接通，电动机按操作杆取电，流体对接口按拍送液。
//!
//! 规则在 `mw_fleet` 和 `mw_factory_host::Current`，与单机相同。这些影响工厂做出多少东西，所以每次
//! 改动先进日志再生效；放在工厂推进到此刻之后，重放时在同一时刻再改一遍。
use super::works::Work;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_factory_host::{charge_port, fluid_port, Current};
use mw_fleet::{pocketed, Mouth, Trade};
use mw_world::{BlockId, BlockPos};

impl AuthorityState {
    /// 看一遍充电口、电动机和流体对接口，有变化就记下并改掉，再把分到的电交给载具。
    pub(in crate::authority) fn sync_current(&mut self) -> Result<()> {
        // 刚开服、车队还没认领时先不动，存档里记着的接着用。
        if self.factory.is_none() || self.decks.yard.is_none() && self.decks.any_craft() {
            return Ok(());
        }
        let met = self.plugged()?;
        let yard = self.decks.yard.as_ref();
        let motors = yard.map_or_else(Vec::new, |y| y.fleet.motors());
        let Some(host) = self.factory.as_ref() else {
            return Ok(());
        };
        let mut changes = host.state().current_changes(&met, &motors);
        changes.extend(self.poured()?);
        if !changes.is_empty() {
            self.carry_works(changes.into_iter().map(Work::Current).collect())?;
            self.commit_decks(None, &Default::default(), Vec::new())?;
        }
        if let (Some(yard), Some(host)) = (self.dim.decks.yard.as_mut(), self.dim.factory.as_ref())
        {
            yard.docked.power = met;
            yard.fleet.energize(|at| host.state().motor_share(at));
        }
        Ok(())
    }

    /// 到了送液的拍子就看一遍流体对接口，返回各送多少。
    fn poured(&mut self) -> Result<Vec<Current>> {
        let now = self.world.now_ms();
        let beats = self.decks.yard.as_mut().map_or(0, |y| y.pours.beats(now));
        if beats == 0 {
            return Ok(Vec::new());
        }
        let met = self.piped()?;
        let locks = &self.chests.containers.locks;
        let raw = |p: BlockPos| [p.x, p.y, p.z];
        let allows = |by, target| {
            let owner = locks.get(raw(by)).map_or(0, |a| a.owner());
            locks.allows(raw(target), owner)
        };
        let host = self.factory.as_ref();
        let out = host.map_or_else(Vec::new, |h| h.state().pours(&met, beats, allows));
        if let Some(yard) = self.decks.yard.as_mut() {
            yard.docked.fluids = met;
        }
        Ok(out)
    }

    /// 此刻面对面的流体对接口。
    fn piped(&self) -> Result<Vec<(BlockPos, BlockPos)>> {
        let mouth = |name: &str| {
            let port = fluid_port(name)?;
            let trade = if port.sends {
                Trade::Pours
            } else {
                Trade::Drinks
            };
            let toward = port.toward;
            Some(Mouth { toward, trade })
        };
        let named = |b: BlockId| mouth(self.catalog.block_names.get(b.0 as usize)?);
        let mut aboard = self.decks.running.find(named).peekable();
        let Some(yard) = self.decks.yard.as_ref().filter(|_| aboard.peek().is_some()) else {
            return Ok(Vec::new());
        };
        let name = self.block_names_near()?;
        let ground = |at: BlockPos| mouth(name([at.x, at.y, at.z])?);
        Ok(yard.fleet.docked(aboard, ground).fluids)
    }

    /// 此刻面对面的充电口。
    fn plugged(&self) -> Result<Vec<(BlockPos, BlockPos)>> {
        let (Some(yard), Some(host)) = (self.decks.yard.as_ref(), self.factory.as_ref()) else {
            return Ok(Vec::new());
        };
        let ports = host.state().charge_ports();
        if ports.iter().all(|at| pocketed(*at).is_none()) {
            return Ok(Vec::new());
        }
        let name = self.block_names_near()?;
        let mouth = |at: BlockPos| {
            let toward = charge_port(name([at.x, at.y, at.z])?)?;
            let trade = Trade::Power;
            Some(Mouth { toward, trade })
        };
        let aboard = ports.iter().filter_map(|&at| {
            let (key, cell) = pocketed(at)?;
            Some((key, cell, mouth(at)?))
        });
        Ok(yard.fleet.docked(aboard, mouth).power)
    }
}
