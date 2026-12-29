//! 便携无线库网终端命令分发（绑核、分档升级、电量管理、工艺卡与任务查询）。

use std::str::SplitAsciiWhitespace;

use mw_vault::access::{Perm, PlayerId};
use mw_vault::job::State;
use mw_vault::wireless_config::{TerminalTier, WirelessRules};
use mw_vault::wireless_terminal::{TerminalError, WirelessTerminal};

use crate::commands::{check_pos, ensure_end, next_num, parse_pos};
use crate::system::VaultSystem;
use crate::wireless_codec::make_assembly_card;
use crate::wireless_relay_ops::{exec_infra, exec_relay};
use crate::wireless_term_ops::{exec_order, exec_stock_op};

pub(crate) fn err_msg(e: TerminalError) -> String {
    format!("无线终端拒绝操作：{e:?}")
}

pub(crate) fn check_actor(
    player: Option<PlayerId>,
    parts: &mut SplitAsciiWhitespace<'_>,
) -> Result<PlayerId, String> {
    let id = next_num(parts, "actor")?;
    if player.is_some_and(|p| p != id) {
        return Err("操作者与会话身份不符".into());
    }
    Ok(id)
}

fn need_perm(sys: &VaultSystem, player: Option<PlayerId>, need: Perm) -> Result<(), String> {
    if let Some(p) = player {
        if !sys.acl.perm(p).has(need) {
            return Err("操作者缺少对应的库网权限".into());
        }
    }
    Ok(())
}

pub(crate) fn need_manage(sys: &VaultSystem, player: Option<PlayerId>) -> Result<(), String> {
    if let Some(p) = player {
        if !sys.acl.perm(p).has(Perm::MANAGE) {
            return Err("操作者缺少管理权限".into());
        }
    }
    Ok(())
}

pub(crate) fn exec_wireless(
    sys: &mut VaultSystem,
    player: Option<PlayerId>,
    now_ms: u64,
    op: &str,
    parts: &mut SplitAsciiWhitespace<'_>,
) -> Result<Option<Vec<u8>>, String> {
    if let Some(res) = exec_infra(sys, player, now_ms, op, parts)? {
        return Ok(Some(res));
    }
    let rules = WirelessRules::default();
    let res = match op {
        "wt_bind" => {
            let actor = check_actor(player, parts)?;
            let term_id: u64 = next_num(parts, "term_id")?;
            let net = next_num(parts, "net")?;
            let core_area = next_num(parts, "core_area")?;
            let core_pos = parse_pos(parts)?;
            ensure_end(parts)?;
            check_pos(core_pos)?;
            if let Some((_, old_by, _, _)) = sys
                .wireless
                .terminals
                .get(&term_id)
                .and_then(WirelessTerminal::bound_info)
            {
                if actor != old_by && !sys.acl.perm(actor).has(Perm::MANAGE) {
                    return Err("不能覆盖他人已绑定的无线终端".into());
                }
            }
            let term = sys
                .wireless
                .terminals
                .entry(term_id)
                .or_insert_with(|| WirelessTerminal::new(TerminalTier::Local, rules));
            term.bind_core(
                net,
                core_area,
                [core_pos.x, core_pos.y, core_pos.z],
                actor,
                &sys.acl,
                &sys.wireless.points,
            )
            .map_err(err_msg)?;
            sys.dirty = true;
            Vec::new()
        }
        "wt_upgrade" => {
            need_manage(sys, player)?;
            let _ = check_actor(player, parts)?;
            let term_id: u64 = next_num(parts, "term_id")?;
            let raw = parts.next().ok_or("缺少档位")?;
            let tier = TerminalTier::parse_name(raw).ok_or("未知终端档位")?;
            ensure_end(parts)?;
            let term = sys
                .wireless
                .terminals
                .get_mut(&term_id)
                .ok_or("无线终端不存在")?;
            term.upgrade_tier(tier);
            sys.dirty = true;
            Vec::new()
        }
        "wt_recharge" | "wt_battery" => {
            let need = if op == "wt_recharge" {
                Perm::MANAGE
            } else {
                Perm::VIEW
            };
            need_perm(sys, player, need)?;
            let _ = check_actor(player, parts)?;
            let term_id: u64 = next_num(parts, "term_id")?;
            ensure_end(parts)?;
            let term = sys
                .wireless
                .terminals
                .get_mut(&term_id)
                .ok_or("无线终端不存在")?;
            if op == "wt_recharge" {
                term.recharge(rules);
                sys.dirty = true;
            }
            term.battery().to_le_bytes().to_vec()
        }
        "wt_card_add" => {
            need_manage(sys, player)?;
            let _ = check_actor(player, parts)?;
            let card_id = next_num(parts, "card_id")?;
            let in_key = next_num(parts, "in_key")?;
            let in_qty = next_num(parts, "in_qty")?;
            let out_key = next_num(parts, "out_key")?;
            let out_qty = next_num(parts, "out_qty")?;
            let duration_ms = next_num(parts, "duration_ms")?;
            ensure_end(parts)?;
            let card = make_assembly_card(card_id, in_key, in_qty, out_key, out_qty, duration_ms);
            if !sys.wireless.add_card(card) {
                return Err("工艺卡编号重复或参数非法".into());
            }
            sys.dirty = true;
            Vec::new()
        }
        "wt_query" | "wt_insert" | "wt_extract" => exec_stock_op(sys, player, op, parts, rules)?,
        "wt_order" => exec_order(sys, player, now_ms, parts, rules)?,
        "wt_job" => {
            need_perm(sys, player, Perm::VIEW)?;
            let _ = check_actor(player, parts)?;
            let job_id: u64 = next_num(parts, "job_id")?;
            ensure_end(parts)?;
            let b = match sys.wireless.engine.job(job_id).map(|j| j.state) {
                Some(State::Running) => 0u8,
                Some(State::Done) => 1u8,
                Some(State::Cancelled) => 2u8,
                None => 255u8,
            };
            vec![b]
        }
        "relay_add" | "relay_auth" | "relay_charge" | "relay_transfer" => {
            exec_relay(sys, player, now_ms, op, parts, rules)?
        }
        _ => return Ok(None),
    };
    Ok(Some(res))
}
