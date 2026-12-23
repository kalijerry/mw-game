//! `/summon <种类> <x> <y> <z> [persistent|ephemeral]`：在指定位置生成一只生物。
//!
//! 需要创造指令权限。回执是 `summoned <编号>`；种类没登记时拒绝。

use super::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_runtime::Residency;

/// 一次生成请求。
#[derive(Clone, Debug, PartialEq)]
pub struct SummonCmd {
    /// 生物种类名，如 `"base:wanderer"`。
    pub kind: String,
    /// 脚下位置，米。
    pub pos: [f64; 3],
    /// 是否常驻；不写就按种类自己的规定。
    pub residency: Option<Residency>,
}

pub(super) fn parse(args: &[&str]) -> Result<ServerCommand> {
    const USAGE: &str = "usage: /summon <kind> <x> <y> <z> [persistent|ephemeral]";
    let (kind, at, rest) = match args {
        [kind, x, y, z, rest @ ..] if rest.len() <= 1 => (kind, [x, y, z], rest),
        _ => bail!(USAGE),
    };
    let residency = match rest.first() {
        None => None,
        Some(&"persistent") => Some(Residency::Persistent),
        Some(&"ephemeral") => Some(Residency::Ephemeral),
        Some(_) => bail!(USAGE),
    };
    let mut pos = [0.0; 3];
    for (out, text) in pos.iter_mut().zip(at) {
        *out = text.parse::<f64>().context(USAGE)?;
    }
    let limit = f64::from(mw_world::HORIZONTAL_LIMIT_F32);
    ensure!(
        pos.iter().all(|v| v.is_finite() && v.abs() < limit),
        "position out of range"
    );
    Ok(ServerCommand::Summon(SummonCmd {
        kind: (*kind).to_owned(),
        pos,
        residency,
    }))
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    cmd: &SummonCmd,
) -> Result<ServerCommandReceipt> {
    let pos_mm = cmd.pos.map(|v| (v * 1000.0).round() as Coord);
    let id = st
        .wildlife
        .summon(&cmd.kind, pos_mm, cmd.residency)
        .with_context(|| format!("unknown creature kind: {}", cmd.kind))?;
    st.track_summoned(&cmd.kind, id);
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message: format!("summoned {id}"),
    })
}
