//! 未启用 `husbandry` 特性时的空接线：服务端只保留底座，畜牧包按普通休眠包处理。

use crate::authority::block_table::BlockTable;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_runtime::{PackPlan, StateStore};
use mw_session::PlayerId;

pub(in crate::authority) struct HusbandryServer(std::convert::Infallible);

impl HusbandryServer {
    pub(in crate::authority) fn open(
        _: &PackPlan,
        _: &mut dyn StateStore,
        _: &mw_items::ItemRegistry,
        _: &[String],
        _: i64,
        _: u64,
    ) -> Result<Option<Self>> {
        Ok(None)
    }

    pub(in crate::authority) fn save(&self, _: &mut dyn StateStore) -> Result<()> {
        match self.0 {}
    }

    pub(in crate::authority) fn is_dormant(&self) -> bool {
        match self.0 {}
    }

    pub(in crate::authority) fn skip_dormant_to(&mut self, _: u64) {
        match self.0 {}
    }

    pub(in crate::authority) fn graze(
        &mut self,
        _: &mut crate::authority::wildlife::Wildlife,
        _: &dyn Fn([Coord; 3]) -> Option<mw_behavior::Cell>,
        _: &dyn Fn([Coord; 3]) -> Option<mw_behavior::Cell>,
        _: Round<'_>,
    ) {
        match self.0 {}
    }
}

pub(in crate::authority) const FENCE: &str = "base:pen_fence";
pub(in crate::authority) const FODDER: &str = "fodder";

pub(in crate::authority) struct Round<'a> {
    pub lures: &'a [[Coord; 3]],
    pub people: &'a [[Coord; 3]],
    pub from_ms: u64,
    pub now_ms: u64,
    pub dt_ms: u64,
    pub sim: Option<&'a mw_world::sim_range::SimRange>,
}

pub(in crate::authority) fn open(
    _: &PackPlan,
    _: &mut dyn StateStore,
    _: &mw_items::ItemRegistry,
    _: &[String],
    _: &mut BlockTable,
    _: i64,
    _: u64,
) -> Result<Option<HusbandryServer>> {
    Ok(None)
}

pub(in crate::authority) mod plan {
    use super::*;

    pub(in crate::authority) struct Broken;

    pub(in crate::authority) fn begin(_: &mut AuthorityState) {}

    pub(in crate::authority) fn peek_break(
        _: &AuthorityState,
        _: &AuthorityCommand,
    ) -> Option<Broken> {
        None
    }

    pub(in crate::authority) fn plan_use(
        _: &mut AuthorityState,
        _: &BaseViews<'_>,
        _: PlayerId,
        _: [Coord; 3],
        _: u64,
        _: u64,
    ) -> Result<Option<Planned>> {
        Ok(None)
    }

    pub(in crate::authority) fn settle(
        _: &mut AuthorityState,
        _: mw_session::PlayerId,
        _: Option<Broken>,
    ) {
    }
}

impl AuthorityState {
    pub(in crate::authority) fn saddle_target(&self, _: u64) -> Option<[Coord; 3]> {
        None
    }

    pub(in crate::authority) fn step_husbandry(&mut self) -> Result<()> {
        Ok(())
    }
}

pub(in crate::authority) mod sample {
    pub(in crate::authority) use super::hunt::run;
}

pub(in crate::authority) mod hunt {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use anyhow::Result;
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn run(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> Option<Result<CommandReceipt>> {
        None
    }
}

pub(in crate::authority) mod tend {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use anyhow::{bail, Result};
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn run(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> Result<CommandReceipt> {
        bail!("husbandry unavailable")
    }
}

impl crate::authority::state::AuthorityState {
    #[allow(dead_code)]
    pub(in crate::authority) fn arrow_hunt(&mut self, _: u64, _: [i32; 3]) -> anyhow::Result<()> {
        Ok(())
    }
}
