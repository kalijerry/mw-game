//! 服务端门网络宿主：装配 `mw_packs::gates::GatesModule`（单机与联机共用主维度一份权威状态），
//! 提供 `/gate` 命令解析、执行以及地址簿只读摘要。

use crate::authority::srv_cmd::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_packs::gates::{
    address_text, parse_address, GatesModule, GatesSnapshot, LinkPhase, GATES_ID,
};
use mw_runtime::{ModuleSet, PackPlan, RawCmd};
use mw_session::PlayerId;
use mw_worldgen::dimension::DimensionId;

const USAGE: &str = "usage: /gate [list|status|add <level> <label>|dial <id|addr> <dist>|accept <0|1> <0|1>|close|pass <level>|supply <energy> <count> <capacity>|entrance|trial <zone> <qty>]";

/// 主维度挂载门网络模块（世界级单份，避免跨维度各建一套地址簿）。
pub(in crate::authority) fn attach(set: &mut ModuleSet, plan: &PackPlan) {
    if plan.contains("gates") {
        set.add(GatesModule);
    }
}

/// 解析 `/gate` 命令；只读查询与写操作区分权限。
pub(in crate::authority) fn parse(args: &[&str]) -> Result<ServerCommand> {
    let (line, write) = match args {
        [] | ["list"] | ["status"] => ("status".to_owned(), false),
        ["add", level, label] => {
            let _: u8 = level.parse().context("invalid clearance level")?;
            ensure!(
                !label.is_empty() && label.len() <= 80,
                "gate label must be 1..=80 bytes"
            );
            (format!("gate {level} {label}"), true)
        }
        ["supply", energy, count, cap] => {
            let _: u64 = energy.parse().context("invalid energy")?;
            let _: u64 = count.parse().context("invalid count")?;
            let _: u64 = cap.parse().context("invalid capacity")?;
            (format!("supply {energy} {count} {cap}"), true)
        }
        ["dial", target, dist] => {
            ensure!(!target.is_empty(), "invalid gate target");
            let _: u32 = dist.parse().context("invalid distance segments")?;
            (format!("dial {target} {dist}"), true)
        }
        ["accept", people, cargo] => {
            ensure!(
                matches!(*people, "0" | "1") && matches!(*cargo, "0" | "1"),
                "accept flags must be 0 or 1"
            );
            (format!("accept {people} {cargo}"), true)
        }
        ["close"] => ("close".to_owned(), true),
        ["entrance"] => ("entrance".to_owned(), true),
        ["pass", level] => {
            let _: u8 = level.parse().context("invalid clearance level")?;
            (format!("pass {level}"), true)
        }
        ["trial", zone, qty] => {
            let _: u8 = zone.parse().context("invalid zone")?;
            let _: u32 = qty.parse().context("invalid quantity")?;
            (format!("trial {zone} {qty}"), true)
        }
        _ => bail!("{USAGE}"),
    };
    Ok(ServerCommand::Gate { line, write })
}

/// 生成地址簿与门网络状态的多行只读摘要（供手持地址簿右键与 `/gate status` 共用）。
pub(in crate::authority) fn summary_lines(st: &mut AuthorityState) -> Vec<String> {
    let main = DimensionId::main();
    let snap = st
        .in_dim(&main, |s| {
            s.world
                .snapshot_of::<GatesSnapshot>(GATES_ID)
                .map(|(_, v)| v.clone())
        })
        .ok()
        .flatten();
    let Some(snap) = snap else {
        return vec!["当前世界未启用门网络。请新建带 gates 玩法包的世界。".to_owned()];
    };
    if snap.entries.is_empty() && snap.link.is_none() && snap.energy == 0 {
        return vec![
            "地址簿为空：当前世界还没有登记门地址。可用 /gate add <门槛> <名称> 登记门，或搭配寻址晶体合成门址卡与六厅引路图。"
                .to_owned(),
        ];
    }
    let link_text = match snap.link {
        None => "空闲".to_owned(),
        Some((addr, phase)) => {
            let phase_zh = match phase {
                LinkPhase::Dialing => "拨号中",
                LinkPhase::Open => "已开启",
                LinkPhase::Closed => "已关闭",
            };
            format!("{phase_zh} → {}", address_text(addr))
        }
    };
    let ends = snap.ends;
    let mut lines = Vec::with_capacity(2 + snap.entries.len());
    lines.push(format!(
        "地址簿（已登记 {} 座门）：链路 {link_text}，能量 {}，货运 待发 {}/在途 {}/已收 {}/余量 {}",
        snap.entries.len(),
        snap.energy,
        ends.sender_stock,
        ends.in_transit,
        ends.receiver_stock,
        ends.receiver_free
    ));
    for (i, (addr, label)) in snap.entries.iter().enumerate() {
        let level = snap.destinations.get(i).map_or(0, |(_, lv)| *lv);
        lines.push(format!(
            "{i}. {label} [{}] 门槛 {level}",
            address_text(*addr)
        ));
    }
    lines
}

/// 若 `dial` 目标写成 8 位门地址，按主维度地址簿换算为建造序号。
fn resolve_dial(line: &str, snap: &GatesSnapshot) -> Result<String> {
    let parts: Vec<&str> = line.split_ascii_whitespace().collect();
    let ["dial", target, dist] = parts.as_slice() else {
        return Ok(line.to_owned());
    };
    if target.len() != 8 && target.parse::<usize>().is_ok() {
        return Ok(line.to_owned());
    }
    let addr =
        parse_address(target).ok_or_else(|| anyhow!("门地址格式无效，应为序号或 8 位地址"))?;
    let idx = snap
        .entries
        .iter()
        .position(|(a, _)| *a == addr)
        .ok_or_else(|| anyhow!("未知门地址，未扣能量"))?;
    Ok(format!("dial {idx} {dist}"))
}

fn format_output(line: &str, output: &[u8]) -> String {
    let verb = line.split_ascii_whitespace().next().unwrap_or("");
    match verb {
        "gate" | "pass" => match std::str::from_utf8(output) {
            Ok(addr) => format!("ok: {addr}"),
            Err(_) => format!("ok: {line}"),
        },
        "entrance" => match output {
            [1] => "ok: entrance opened".to_owned(),
            [0] => "ok: entrance already open".to_owned(),
            _ => format!("ok: {line}"),
        },
        "trial" if output.len() == 4 => {
            let rem = u32::from_le_bytes(output.try_into().expect("4 bytes"));
            format!("ok: trial remaining {rem}")
        }
        _ => format!("ok: {line}"),
    }
}

/// 执行 `/gate` 命令。只读查询直接返回摘要；写操作提交到主维度 `base:gates` 系统。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    line: &str,
    write: bool,
) -> Result<ServerCommandReceipt> {
    if !write {
        return Ok(ServerCommandReceipt {
            outcome: ServerCommandOutcome::Applied,
            revision: 0,
            chunk: None,
            message: summary_lines(st).join("\n"),
        });
    }
    let main = DimensionId::main();
    let result = st.in_dim(&main, |s| -> Result<(u64, String)> {
        let rev = s
            .world
            .revision(GATES_ID)
            .context("gates pack is not enabled")?;
        let snap = s
            .world
            .snapshot_of::<GatesSnapshot>(GATES_ID)
            .context("gates snapshot missing")?
            .1;
        let payload_line = resolve_dial(line, snap)?;
        let payload_line = if payload_line.starts_with("pass ") {
            format!("{payload_line} {}", player.0)
        } else {
            payload_line
        };
        let op = rev.checked_add(1).context("gates revision exhausted")?;
        let receipt = s
            .world
            .submit(RawCmd {
                target: GATES_ID.into(),
                player: crate::authority::writers::GATES,
                op,
                expected_revision: rev,
                payload: payload_line.as_bytes().to_vec(),
            })
            .map_err(|e| anyhow!("gate command rejected: {e:?}"))?;
        Ok((
            receipt.revision,
            format_output(&payload_line, &receipt.output),
        ))
    })?;
    let (revision, message) = result?;
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision,
        chunk: None,
        message,
    })
}
