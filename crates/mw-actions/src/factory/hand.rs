//! 机器窗口里经过鼠标的搬运：从手上那堆放进机器，或从机器拿到手上。

use super::run::{guard, run_checked};
use super::{FactoryRequest, FactoryStages, FactoryViews};
use crate::base::keys::res_key;
use crate::Outcome;
use mw_mod_factory::Kind;
use mw_mod_player::Op;
use mw_runtime::action::{Reject, ResKey};

/// 玩家一侧的物品放在哪。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Stock {
    Bag,
    /// 鼠标上拿着的那一堆。
    Hand,
}

/// 同 [`super::run_factory`]，但物品从鼠标上拿着的那堆放进机器，或从机器拿到鼠标上。
/// 只收放入、加燃料、取走和取回。
pub fn run_factory_hand(
    views: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    if !matches!(
        req.action.kind,
        Kind::Insert | Kind::Fuel | Kind::Take | Kind::Withdraw
    ) {
        return Err(Reject::Invalid("这个操作不经过鼠标上的物品"));
    }
    guard(views, req)?;
    run_checked(views, req, Stock::Hand)
}

/// 鼠标上拿着的堆：背包键与件数。
fn held(v: &FactoryViews<'_>, player: u64) -> Result<Option<(ResKey, u32)>, Reject> {
    let core = v.base.player.core(player).ok_or(Reject::Missing)?;
    let cursor = core.active().cursor.0;
    Ok(cursor.map(|s| (res_key(v.base.player.registry(), s), s.count)))
}

/// 手上拿着几件 `key`；空手或拿着别的为 `None`。
pub(super) fn count(
    v: &FactoryViews<'_>,
    player: u64,
    key: &ResKey,
) -> Result<Option<u32>, Reject> {
    Ok(held(v, player)?.filter(|h| h.0 == *key).map(|h| h.1))
}

/// `wanted` 件里手上接得住几件：只能接同一种，接到堆叠上限为止。
pub(super) fn room(
    v: &FactoryViews<'_>,
    player: u64,
    key: &ResKey,
    wanted: u32,
) -> Result<u32, Reject> {
    let have = match held(v, player)? {
        Some((k, n)) if k == *key => n,
        Some(_) => return Err(Reject::Invalid("鼠标上拿着别的东西")),
        None => 0,
    };
    let reg = v.base.player.registry();
    let max = reg.max_stack(reg.id(&key.item).ok_or(Reject::Missing)?);
    Ok(wanted.min(max.saturating_sub(have)))
}

/// 把取出的 `n` 件并到手上。
pub(super) fn give(v: &FactoryViews<'_>, player: u64, key: ResKey, n: u32) -> Result<Op, Reject> {
    let from = held(v, player)?;
    let have = from.as_ref().map_or(0, |h| h.1);
    Ok(Op::SetCursor {
        to: Some((key, have + n)),
        from,
    })
}
