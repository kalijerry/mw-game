//! `/summon <种类> [<x> <y> <z>] [persistent|ephemeral]`：生成一只生物。
//!
//! 需要创造指令权限。省略坐标时默认生成在发令玩家脚下；坐标支持 `~` 与 `~<偏移>`
//! 相对偏移（如 `~ ~1 ~-2`）。回执是 `summoned <编号>`；种类没登记时拒绝。

use super::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_runtime::Residency;
use mw_session::PlayerId;

const USAGE: &str = "usage: /summon <kind> [<x> <y> <z>] [persistent|ephemeral]";

/// 生成坐标分量：绝对世界坐标或相对发令玩家脚下的偏移（`~` / `~<offset>`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SummonCoord {
    /// 绝对世界坐标（米）。
    Abs(f64),
    /// 相对发令玩家脚下的偏移（米），`~` 等价于 `Rel(0.0)`。
    Rel(f64),
}

impl SummonCoord {
    fn parse(raw: &str, limit: f64) -> Result<Self> {
        let parsed = if let Some(rest) = raw.strip_prefix('~') {
            if rest.is_empty() {
                Self::Rel(0.0)
            } else {
                let offset = rest.parse::<f64>().context(USAGE)?;
                Self::Rel(offset)
            }
        } else {
            Self::Abs(raw.parse::<f64>().context(USAGE)?)
        };
        let v = match parsed {
            Self::Abs(v) | Self::Rel(v) => v,
        };
        ensure!(v.is_finite() && v.abs() < limit, "position out of range");
        Ok(parsed)
    }

    /// 结合发令玩家脚下坐标解析为绝对世界坐标（米）。
    #[must_use]
    pub fn resolve(self, origin: f64) -> f64 {
        match self {
            Self::Abs(v) => v,
            Self::Rel(d) => origin + d,
        }
    }
}

/// 一次生成请求。
#[derive(Clone, Debug, PartialEq)]
pub struct SummonCmd {
    /// 生物种类名，如 `"base:wanderer"`。
    pub kind: String,
    /// 生成位置；`None` 表示省略坐标，默认生成在发令玩家脚下。
    pub pos: Option<[SummonCoord; 3]>,
    /// 是否常驻；不写就按种类自己的规定。
    pub residency: Option<Residency>,
}

fn parse_residency(word: &str) -> Result<Residency> {
    match word {
        "persistent" => Ok(Residency::Persistent),
        "ephemeral" => Ok(Residency::Ephemeral),
        _ => bail!(USAGE),
    }
}

pub(super) fn parse(args: &[&str]) -> Result<ServerCommand> {
    let limit = f64::from(mw_world::HORIZONTAL_LIMIT_F32);
    let (kind, pos, residency) = match args {
        [kind] => (*kind, None, None),
        [kind, word] => (*kind, None, Some(parse_residency(word)?)),
        [kind, x, y, z, rest @ ..] if rest.len() <= 1 => {
            let coords = [
                SummonCoord::parse(x, limit)?,
                SummonCoord::parse(y, limit)?,
                SummonCoord::parse(z, limit)?,
            ];
            let residency = rest.first().map(|w| parse_residency(w)).transpose()?;
            (*kind, Some(coords), residency)
        }
        _ => bail!(USAGE),
    };
    Ok(ServerCommand::Summon(SummonCmd {
        kind: kind.to_owned(),
        pos,
        residency,
    }))
}

fn resolve_pos(
    pos: Option<[SummonCoord; 3]>,
    player_feet: impl FnOnce() -> Result<[f64; 3]>,
) -> Result<[f64; 3]> {
    let resolved = match pos {
        Some([SummonCoord::Abs(x), SummonCoord::Abs(y), SummonCoord::Abs(z)]) => [x, y, z],
        Some(coords) => {
            let origin = player_feet()?;
            [
                coords[0].resolve(origin[0]),
                coords[1].resolve(origin[1]),
                coords[2].resolve(origin[2]),
            ]
        }
        None => player_feet()?,
    };
    let limit = f64::from(mw_world::HORIZONTAL_LIMIT_F32);
    ensure!(
        resolved.iter().all(|v| v.is_finite() && v.abs() < limit),
        "position out of range"
    );
    Ok(resolved)
}

/// 校验当前难度下是否允许生成指定生物（供 `/summon` 与召唤卵共用）。
pub(in crate::authority) fn check_allowed(st: &AuthorityState, kind: &str) -> Result<()> {
    ensure!(
        !st.server.srv_world.peaceful() || !crate::authority::combat::is_hostile(kind),
        "和平难度下不能召唤敌对生物"
    );
    Ok(())
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    cmd: &SummonCmd,
) -> Result<ServerCommandReceipt> {
    check_allowed(st, &cmd.kind)?;
    let resolved = resolve_pos(cmd.pos, || {
        st.player_feet(player).context("player position unknown")
    })?;
    let pos_mm = resolved.map(|v| (v * 1000.0).round() as Coord);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_cmd(line: &str) -> SummonCmd {
        match ServerCommand::parse(line).unwrap_or_else(|e| panic!("{line}: {e}")) {
            ServerCommand::Summon(cmd) => cmd,
            other => panic!("expected Summon for {line}, got {other:?}"),
        }
    }

    #[test]
    fn omitted_coordinates_default_to_player_feet() {
        let cmd = parse_cmd("/summon base:wanderer");
        assert_eq!(cmd.pos, None);
        assert_eq!(cmd.residency, None);
        let at = resolve_pos(cmd.pos, || Ok([12.5, 64.0, -7.25])).unwrap();
        assert_eq!(at, [12.5, 64.0, -7.25]);

        let cmd_p = parse_cmd("/summon base:wanderer persistent");
        assert_eq!(cmd_p.pos, None);
        assert_eq!(cmd_p.residency, Some(Residency::Persistent));
    }

    #[test]
    fn relative_and_mixed_coordinates_resolve_against_player_feet() {
        let cmd = parse_cmd("/summon base:wanderer ~ ~1 ~-2 ephemeral");
        assert_eq!(
            cmd.pos,
            Some([
                SummonCoord::Rel(0.0),
                SummonCoord::Rel(1.0),
                SummonCoord::Rel(-2.0)
            ])
        );
        assert_eq!(cmd.residency, Some(Residency::Ephemeral));
        let at = resolve_pos(cmd.pos, || Ok([10.0, 65.0, 20.0])).unwrap();
        assert_eq!(at, [10.0, 66.0, 18.0]);

        let mixed = parse_cmd("/summon base:wanderer 4 ~2.5 ~");
        let at = resolve_pos(mixed.pos, || Ok([100.0, 50.0, -3.5])).unwrap();
        assert_eq!(at, [4.0, 52.5, -3.5]);
    }

    #[test]
    fn invalid_and_out_of_bounds_coordinates_are_rejected() {
        assert!(ServerCommand::parse("/summon base:wanderer ~NaN 0 0").is_err());
        assert!(ServerCommand::parse("/summon base:wanderer inf 0 0").is_err());
        assert!(ServerCommand::parse("/summon base:wanderer ~ ~1").is_err());
        assert!(ServerCommand::parse("/summon base:wanderer 1 2 3 bad").is_err());
        let near_edge = f64::from(mw_world::HORIZONTAL_LIMIT_F32) - 1.0;
        let cmd = parse_cmd("/summon base:wanderer ~5 0 0");
        assert!(resolve_pos(cmd.pos, || Ok([near_edge, 64.0, 0.0])).is_err());
    }
}
