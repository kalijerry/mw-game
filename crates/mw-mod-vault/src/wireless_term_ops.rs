//! 便携无线库网终端的远程存取与自动合成下单命令执行。

use std::str::SplitAsciiWhitespace;

use mw_vault::access::PlayerId;
use mw_vault::media::Medium;
use mw_vault::plan::{FirstMaker, Request};
use mw_vault::processor::Processor;
use mw_vault::wireless::Area;
use mw_vault::wireless_config::WirelessRules;
use mw_vault::wireless_terminal::{TerminalCtx, WirelessTerminal};
use mw_world::BlockPos;

use crate::commands::{ensure_end, next_num, parse_medium, parse_pos};
use crate::system::{VaultChanged, VaultSystem};
use crate::wireless_ops::{check_actor, err_msg};

type TermLoc = (u64, u64, Area, [mw_runtime::Coord; 3], BlockPos);

fn parse_term_loc(parts: &mut SplitAsciiWhitespace<'_>) -> Result<TermLoc, String> {
    let term_id = next_num(parts, "term_id")?;
    let op = next_num(parts, "op")?;
    let area = next_num(parts, "area")?;
    let pos = parse_pos(parts)?;
    let term_pos = parse_pos(parts)?;
    Ok((term_id, op, area, [pos.x, pos.y, pos.z], term_pos))
}

fn fp_of(tag: u64, a: u64, b: u64, c: u64) -> u64 {
    tag.rotate_left(13) ^ a.wrapping_mul(0x9E37_79B9) ^ b.rotate_left(29) ^ c
}

fn check_same_zone(
    sys: &VaultSystem,
    core_at: [mw_runtime::Coord; 3],
    term: BlockPos,
) -> Result<(), String> {
    let core = BlockPos::new(core_at[0], core_at[1], core_at[2]);
    let cz = sys.net.site.zone_key(core).ok_or("主库网核心离线")?;
    let tz = sys.net.site.zone_key(term).ok_or("目标终端离线")?;
    if cz != tz {
        return Err("目标终端与绑定核心不在同一张库网".into());
    }
    Ok(())
}

pub(crate) fn exec_stock_op(
    sys: &mut VaultSystem,
    player: Option<PlayerId>,
    op: &str,
    parts: &mut SplitAsciiWhitespace<'_>,
    rules: WirelessRules,
) -> Result<Vec<u8>, String> {
    let holder = check_actor(player, parts)?;
    let (term_id, op_id, area, pos, term_pos) = parse_term_loc(parts)?;
    let medium = parse_medium(parts)?;
    let key: u32 = next_num(parts, "key")?;
    let amount = if op == "wt_query" {
        0
    } else {
        next_num(parts, "amount")?
    };
    ensure_end(parts)?;
    if op != "wt_query" && amount == 0 {
        return Err("存取数量必须大于 0".into());
    }
    let core_at = sys
        .wireless
        .terminals
        .get(&term_id)
        .ok_or("无线终端不存在")?
        .bound_info()
        .ok_or("无线终端未绑定")?
        .3;
    check_same_zone(sys, core_at, term_pos)?;
    let ctx = TerminalCtx {
        holder,
        area,
        pos,
        acl: &sys.acl,
        points: &sys.wireless.points,
        relays: &sys.wireless.xrelays,
        residency: &sys.wireless.area_tickets,
        rules,
    };
    let med_b = u64::from(medium == Medium::Fluid);
    let term = sys
        .wireless
        .terminals
        .get_mut(&term_id)
        .ok_or("无线终端不存在")?;
    let moved = match op {
        "wt_query" => {
            let stock = sys.net.stock(term_pos).ok_or("目标终端离线")?;
            return term
                .query(
                    op_id,
                    fp_of(1, med_b, u64::from(key), 0),
                    &ctx,
                    &stock,
                    medium,
                    key,
                )
                .map(|n| n.to_le_bytes().to_vec())
                .map_err(err_msg);
        }
        "wt_insert" => {
            let mut stock = sys.net.stock(term_pos).ok_or("目标终端离线")?;
            term.put(
                op_id,
                fp_of(2, med_b, u64::from(key), amount),
                &ctx,
                &mut stock,
                medium,
                key,
                amount,
            )
            .map_err(err_msg)?
        }
        _ => {
            let mut stock = sys.net.stock(term_pos).ok_or("目标终端离线")?;
            term.take(
                op_id,
                fp_of(3, med_b, u64::from(key), amount),
                &ctx,
                &mut stock,
                medium,
                key,
                amount,
            )
            .map_err(err_msg)?
        }
    };
    if moved > 0 {
        let count = i64::try_from(moved).unwrap_or(i64::MAX);
        let delta = if op == "wt_insert" {
            sys.total_inserted = sys.total_inserted.saturating_add(moved);
            count
        } else {
            sys.total_extracted = sys.total_extracted.saturating_add(moved);
            -count
        };
        sys.dirty = true;
        sys.queued.push(VaultChanged {
            terminal: [term_pos.x, term_pos.y, term_pos.z],
            medium,
            key,
            delta,
        });
    }
    Ok(moved.to_le_bytes().to_vec())
}

pub(crate) fn exec_order(
    sys: &mut VaultSystem,
    player: Option<PlayerId>,
    now_ms: u64,
    parts: &mut SplitAsciiWhitespace<'_>,
    rules: WirelessRules,
) -> Result<Vec<u8>, String> {
    let holder = check_actor(player, parts)?;
    let (term_id, op_id, area, pos, term_pos) = parse_term_loc(parts)?;
    let out_key: u32 = next_num(parts, "out_key")?;
    let out_qty: u64 = next_num(parts, "out_qty")?;
    let core_tier: u8 = next_num(parts, "core_tier")?;
    let buf_tier: u8 = next_num(parts, "buf_tier")?;
    ensure_end(parts)?;
    let core_at = sys
        .wireless
        .terminals
        .get(&term_id)
        .and_then(WirelessTerminal::bound_info)
        .ok_or("无线终端未绑定")?
        .3;
    check_same_zone(sys, core_at, term_pos)?;
    let mut stock = sys.net.stock(term_pos).ok_or("目标终端离线")?;
    sys.wireless.engine.advance(now_ms, &mut stock);
    let ctx = TerminalCtx {
        holder,
        area,
        pos,
        acl: &sys.acl,
        points: &sys.wireless.points,
        relays: &sys.wireless.xrelays,
        residency: &sys.wireless.area_tickets,
        rules,
    };
    let req = [Request {
        medium: Medium::Item,
        key: out_key,
        qty: out_qty,
    }];
    let fp = fp_of(
        4,
        u64::from(out_key),
        out_qty,
        (u64::from(core_tier) << 8) | u64::from(buf_tier),
    );
    let engine_op = sys.wireless.next_order_op;
    let term = sys
        .wireless
        .terminals
        .get_mut(&term_id)
        .ok_or("无线终端不存在")?;
    let (job_id, fresh) = term
        .submit_order_with_engine_op(
            op_id,
            engine_op,
            fp,
            &ctx,
            &mut sys.wireless.engine,
            &mut stock,
            &req,
            &FirstMaker,
            Processor::from_tiers(&[core_tier], &[buf_tier]),
        )
        .map_err(err_msg)?;
    if fresh {
        sys.wireless.next_order_op = sys.wireless.next_order_op.saturating_add(1);
        sys.wireless.active_jobs.insert(job_id);
        sys.wireless.order_term = Some(term_pos);
        sys.dirty = true;
    }
    Ok(job_id.to_le_bytes().to_vec())
}
