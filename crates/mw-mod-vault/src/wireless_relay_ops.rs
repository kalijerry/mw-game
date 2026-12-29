//! 无线中继锚点与跨维覆盖配置的运行时命令执行。

use std::collections::BTreeSet;
use std::str::SplitAsciiWhitespace;

use mw_vault::access::PlayerId;
use mw_vault::wireless::{AccessPoint, Area, CrossDimRelay};
use mw_vault::wireless_config::{RelayChannel, RelayMedium, RelayRole, RelayTier, WirelessRules};
use mw_vault::wireless_relay::RelayAnchor;
use mw_world::load_tickets::TicketSource;
use mw_world::ChunkPos;

use crate::commands::{ensure_end, next_num, parse_pos};
use crate::system::VaultSystem;
use crate::wireless_ops::{check_actor, need_manage};

pub(crate) fn exec_infra(
    sys: &mut VaultSystem,
    player: Option<PlayerId>,
    now_ms: u64,
    op: &str,
    parts: &mut SplitAsciiWhitespace<'_>,
) -> Result<Option<Vec<u8>>, String> {
    let out = match op {
        "ticket_sync" => {
            need_manage(sys, player)?;
            let area: Area = next_num(parts, "area")?;
            let center = ChunkPos::new(
                next_num(parts, "cx")?,
                next_num(parts, "cy")?,
                next_num(parts, "cz")?,
            );
            let rh: u8 = next_num(parts, "rh")?;
            let rv: u8 = next_num(parts, "rv")?;
            let exp_raw = parts.next().ok_or("缺少到期时间或 perm")?;
            ensure_end(parts)?;
            let expires = if exp_raw == "perm" {
                None
            } else {
                Some(exp_raw.parse().map_err(|_| "到期时间非法")?)
            };
            sys.wireless
                .area_tickets
                .entry(area)
                .or_default()
                .add(TicketSource::Internal, 0, center, rh, rv, expires, now_ms)
                .map_err(|e| e.to_string())?;
            sys.dirty = true;
            Vec::new()
        }
        "ticket_clear" => {
            need_manage(sys, player)?;
            let area: Area = next_num(parts, "area")?;
            ensure_end(parts)?;
            sys.wireless.area_tickets.remove(&area);
            sys.dirty = true;
            Vec::new()
        }
        "ap_add" => {
            need_manage(sys, player)?;
            let net = next_num(parts, "net")?;
            let area = next_num(parts, "area")?;
            let pos = parse_pos(parts)?;
            let boosters = next_num(parts, "boosters")?;
            let online = next_num::<u8>(parts, "online")? != 0;
            ensure_end(parts)?;
            sys.wireless.points.push(AccessPoint {
                net,
                area,
                at: [pos.x, pos.y, pos.z],
                boosters,
                online,
            });
            sys.dirty = true;
            Vec::new()
        }
        "xrelay_add" => {
            need_manage(sys, player)?;
            let net = next_num(parts, "net")?;
            let from_area = next_num(parts, "from_area")?;
            let to_area = next_num(parts, "to_area")?;
            let from_pos = parse_pos(parts)?;
            let to_pos = parse_pos(parts)?;
            let boosters = next_num(parts, "boosters")?;
            let loss_bps = next_num(parts, "loss_bps")?;
            let online = next_num::<u8>(parts, "online")? != 0;
            let actors_raw = parts.next().ok_or("缺少授权列表")?;
            ensure_end(parts)?;
            let mut authorized = BTreeSet::new();
            for s in actors_raw.split(',').filter(|s| !s.is_empty()) {
                authorized.insert(s.parse().map_err(|_| "授权玩家编号非法")?);
            }
            sys.wireless.xrelays.push(CrossDimRelay {
                net,
                from_area,
                to_area,
                from_at: [from_pos.x, from_pos.y, from_pos.z],
                to_at: [to_pos.x, to_pos.y, to_pos.z],
                boosters,
                loss_bps,
                authorized,
                online,
            });
            sys.dirty = true;
            Vec::new()
        }
        _ => return Ok(None),
    };
    Ok(Some(out))
}

pub(crate) fn exec_relay(
    sys: &mut VaultSystem,
    player: Option<PlayerId>,
    now_ms: u64,
    op: &str,
    parts: &mut SplitAsciiWhitespace<'_>,
    rules: WirelessRules,
) -> Result<Vec<u8>, String> {
    let actor = check_actor(player, parts)?;
    match op {
        "relay_add" => {
            need_manage(sys, player)?;
            let id = next_num(parts, "id")?;
            let net = next_num(parts, "net")?;
            let ch = next_num(parts, "channel")?;
            let medium =
                RelayMedium::parse_name(parts.next().ok_or("缺少介质")?).ok_or("未知中继介质")?;
            let role =
                RelayRole::parse_name(parts.next().ok_or("缺少角色")?).ok_or("未知中继角色")?;
            let tier =
                RelayTier::parse_name(parts.next().ok_or("缺少档位")?).ok_or("未知中继档位")?;
            let area = next_num(parts, "area")?;
            let pos = parse_pos(parts)?;
            let online = next_num::<u8>(parts, "online")? != 0;
            let energy_buffer = next_num(parts, "energy")?;
            ensure_end(parts)?;
            let anchor = RelayAnchor {
                id,
                channel: RelayChannel { net, id: ch },
                medium,
                role,
                tier,
                area,
                at: [pos.x, pos.y, pos.z],
                online,
                energy_buffer,
                authorized: BTreeSet::from([actor]),
            };
            sys.wireless
                .relays
                .add_anchor(anchor)
                .map_err(|e| format!("添加中继失败：{e:?}"))?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "relay_auth" => {
            need_manage(sys, player)?;
            let id = next_num(parts, "id")?;
            let target = next_num(parts, "target")?;
            ensure_end(parts)?;
            sys.wireless
                .relays
                .authorize(id, target)
                .map_err(|e| format!("授权中继失败：{e:?}"))?;
            sys.dirty = true;
            Ok(Vec::new())
        }
        "relay_charge" => {
            need_manage(sys, player)?;
            let id = next_num(parts, "id")?;
            let amount = next_num(parts, "amount")?;
            ensure_end(parts)?;
            let bal = sys
                .wireless
                .relays
                .charge_anchor(id, amount)
                .map_err(|e| format!("充电失败：{e:?}"))?;
            sys.dirty = true;
            Ok(bal.to_le_bytes().to_vec())
        }
        _ => {
            let tx_id = next_num(parts, "tx_id")?;
            let rx_id = next_num(parts, "rx_id")?;
            let amount = next_num(parts, "amount")?;
            ensure_end(parts)?;
            let tx = sys
                .wireless
                .relays
                .transfer(
                    tx_id,
                    rx_id,
                    actor,
                    amount,
                    now_ms,
                    &sys.wireless.area_tickets,
                    rules,
                )
                .map_err(|e| format!("中继传输失败：{e:?}"))?;
            sys.dirty = true;
            let mut out = Vec::with_capacity(24);
            out.extend_from_slice(&tx.sent.to_le_bytes());
            out.extend_from_slice(&tx.received.to_le_bytes());
            out.extend_from_slice(&tx.energy_spent.to_le_bytes());
            Ok(out)
        }
    }
}
