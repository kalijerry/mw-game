//! 节点上的提速件、扩位件和调度模块：装上从背包扣，拆下退回背包。
//!
//! 与面件同一套记账（[`super::cover::settle`]）。创造模式不动背包。

use super::cover::settle;
use super::hand::Stock;
use super::run::run_checked;
use super::{FactoryRequest, FactoryStages, FactoryViews};
use crate::base::player_ops::Book;
use crate::{Outcome, Part};
use mw_mod_factory::{check_in, FactoryDomain, Intent};
use mw_mod_player::{Mode, Op};
use mw_runtime::action::{Reject, ResKey};
use std::collections::BTreeMap;

fn counts(before: &[String], after: &[String]) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for key in after {
        *out.entry(key.clone()).or_default() += 1;
    }
    for key in before {
        *out.entry(key.clone()).or_default() -= 1;
    }
    out.retain(|_, n| *n != 0);
    out
}

/// 不涉及实物件的操作照普通路径走。
pub(super) fn run(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    let action = &req.action;
    let delta = v
        .factory
        .module_change(action.pos, action.kind, &action.item)
        .map(|(before, after)| counts(&before, &after))
        .unwrap_or_default();
    let creative = v
        .base
        .player
        .core(req.player)
        .is_some_and(|c| c.mode == Mode::Creative);
    if delta.is_empty() || creative {
        return run_checked(v, req, Stock::Bag);
    }
    let checked = check_in(
        v.factory,
        &Intent {
            expect_rev: None,
            op: action.clone(),
        },
    )?;
    let factory = Part::of::<FactoryDomain>(&checked);
    // 先退后扣，换件时腾出的格子能接住。
    let give = delta.iter().filter(|(_, n)| **n < 0);
    let take = delta.iter().filter(|(_, n)| **n > 0);
    let ops = give
        .chain(take)
        .map(|(key, &n)| {
            let key = ResKey::plain(key.as_str());
            let count = u32::try_from(n.unsigned_abs()).unwrap_or(u32::MAX);
            let op = if n < 0 {
                Op::Give { key, count }
            } else {
                Op::Take { key, count }
            };
            (op, Book::Keep)
        })
        .collect();
    settle(v, req, factory, &checked.plan, ops)
}
