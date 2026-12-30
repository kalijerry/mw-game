//! 进食：饮食（核对能吃）→ 玩家（扣 1 件，`Burn(Consume)`）。任一步拒绝都不扣料。
//!
//! 普通进食的格号用于识别食物，扣除同种一件。自动喂食精确扣除入选格的一份，并保护锁格。

use super::{LifePlans, LifeViews};
use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::Part;
use mw_items::survival_qol::FeedSource;
use mw_mod_diet::{DietDomain, Intent, Op as DietOp};
use mw_mod_player::Op;
use mw_runtime::action::{Domain, Reject, ResKey};

pub(crate) fn legacy_source(
    v: &LifeViews<'_>,
    player: u64,
    slot: u16,
) -> Result<FeedSource, Reject> {
    let core = v.base.player.core(player).ok_or(Reject::Missing)?;
    let at = usize::from(slot);
    Ok(match at.checked_sub(core.active().inv.len()) {
        None => FeedSource::Inv(at),
        Some(packed) => FeedSource::Pack(packed),
    })
}

fn food(v: &LifeViews<'_>, player: u64, source: FeedSource) -> Result<ResKey, Reject> {
    let core = v.base.player.core(player).ok_or(Reject::Missing)?;
    let inv = core.active();
    let stack = match source {
        FeedSource::Inv(i) => inv.inv.get(i),
        FeedSource::Pack(i) => inv.pack.get(i),
    };
    let stack = stack.ok_or(Reject::Missing)?;
    Ok(res_key(v.base.player.registry(), stack))
}

pub(crate) fn check_diet(
    v: &LifeViews<'_>,
    player: u64,
    source: FeedSource,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let intent = Intent {
        player,
        expect_rev: None,
        op: DietOp::Eat {
            food: food(v, player, source)?,
        },
    };
    let checked = DietDomain::check(v.diet, &intent)?;
    plans.diet.push(checked.plan.clone());
    Ok(Part::of::<DietDomain>(&checked))
}

pub(crate) fn check_player(
    v: &LifeViews<'_>,
    player: u64,
    source: FeedSource,
    exact: bool,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let key = food(v, player, source)?;
    let take = match (exact, source) {
        (false, _) => Op::Take { key, count: 1 },
        (true, FeedSource::Inv(i)) => {
            let core = v.base.player.core(player).ok_or(Reject::Missing)?;
            if core.active().locked.contains(&i) {
                return Err(Reject::Invalid("自动喂食不能使用锁定格"));
            }
            Op::TakeSlot {
                slot: u16::try_from(i).map_err(|_| Reject::Missing)?,
                key,
                count: 1,
            }
        }
        (true, FeedSource::Pack(i)) => Op::TakePack {
            slot: u16::try_from(i).map_err(|_| Reject::Missing)?,
            key,
            count: 1,
        },
    };
    player_part(&v.base, player, vec![(take, Book::Keep)], &mut plans.base)
}
