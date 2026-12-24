//! `base:actions` 钩子：逐条取请求，核对、提交，把结果交回帧。

use super::bridge::{close_players, open_boxes, open_fill_boxes, open_players, sync_box};
use super::snapshot::{Aim, TerrainSnap};
use super::writer::WorldWriter;
use super::{pickup, Action, ActionHost, ActionResult, Req, SpecTable, Tag, LOCAL_PLAYER};
use crate::production::{Frame, PlayState};
use mw_actions::base::{commit, run_base, BaseHosts, BaseStages, BaseViews};
use mw_actions::Request;
use mw_mod_containers::Containers;
use mw_mod_player::PlayersState;
use mw_runtime::action::Reject;
use mw_runtime::local::Interval;
use mw_world::{body::home_of, BlockPos, Coord};
use std::sync::Arc;
mod exec_ops;
use exec_ops::exec;

/// 阶段钩子。没有请求时什么都不做，也不改修订。
pub(crate) fn run_hook(p: &mut PlayState, f: &mut Frame<'_>, t: Interval) -> bool {
    let mut queue = std::mem::take(&mut f.requests);
    queue.splice(0..0, std::mem::take(&mut p.actions.pending));
    if f.survival.is_some() {
        queue.extend(pickup::scan(p.base.loose.all(), f.eye));
        if let Some((loc, eye)) = &f.rider {
            queue.extend(pickup::scan_in(p.base.loose.all(), loc, *eye));
        }
    }
    if queue.is_empty() {
        return false;
    }
    let mut seq = 0u64;
    let Some(s) = f.survival.as_mut() else {
        for req in queue {
            let res = finish(&mut p.actions, req, Err(Reject::Missing), Vec::new());
            f.results.extend(res);
        }
        return true;
    };
    let items = p.base.items.clone();
    let Some(mut players) = open_players(s, &items, f.eye) else {
        for req in queue {
            let res = finish(
                &mut p.actions,
                req,
                Err(Reject::Invalid("物品表不一致")),
                Vec::new(),
            );
            f.results.extend(res);
        }
        return true;
    };
    players.set_recipes(p.base.recipes.clone());
    let specs = p
        .actions
        .specs
        .get_or_insert_with(|| Arc::new(SpecTable::build(f.registry, &p.base.items, f.bindings)))
        .clone();
    let mut changed_any = false;
    for req in queue {
        seq += 1;
        let (out, changed) = match exec(p, f, &mut players, &specs, &req, seq, t.to) {
            Ok((done, changed)) => (Ok(done), changed),
            Err(e) => (Err(e), Vec::new()),
        };
        changed_any |= out.is_ok();
        f.results.extend(finish(&mut p.actions, req, out, changed));
    }
    if let Some(s) = f.survival.as_mut() {
        if !close_players(&players, &items, s) {
            eprintln!("动作钩子：背包写回失败，物品表不一致");
        }
        // 升级槽的增容核会改全局堆叠倍数，写回后与背包对齐。
        s.items.set_stack_factor(s.inv.stack_factor(s.items));
    }
    changed_any
}

/// 记一条结果。自动拾取只在通过时留痕，免得背包满时每帧刷一条拒绝。
fn finish(
    host: &mut ActionHost,
    req: Req,
    outcome: Result<Done, Reject>,
    changed: Vec<BlockPos>,
) -> Option<ActionResult> {
    if req.tag == Tag::Auto && outcome.is_err() {
        return None;
    }
    host.next_op += 1;
    let (outcome, handoff) = match outcome {
        Ok((bytes, handoff)) => (Ok(bytes), handoff),
        Err(e) => (Err(e), None),
    };
    Some(ActionResult {
        op: host.next_op,
        action: req.action,
        outcome,
        handoff,
        tag: req.tag,
        changed,
    })
}

pub(super) type Done = (Vec<u8>, Option<mw_actions::HandoffKind>);
