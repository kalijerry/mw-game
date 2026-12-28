//! 服务端路标命令分发与辅助换算（从 `waypoints.rs` 拆出以保持单文件精简）。

use super::WaypointsServer;
use crate::authority::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_session::PlayerId;
use mw_worldgen::dimension::DimensionId;

/// 回执消息的字节上限（回执编码上限是 512）。
pub(super) const MESSAGE_MAX: usize = 480;

/// 玩家的队友（含自己），升序。暂时没有队伍域，只有自己。
fn mates_of(player: u64) -> Vec<u64> {
    vec![player]
}

pub(super) fn fit(lines: Vec<String>) -> String {
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if out.len() + line.len() + 2 > MESSAGE_MAX {
            out.push_str(&format!("\n... +{}", lines.len() - i));
            break;
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

impl WaypointsServer {
    /// 执行一条 `/waypoint` 子命令，返回回执消息与是否改了状态。
    pub(super) fn run(
        &mut self,
        (player, dim, at): (u64, &str, Option<[f64; 3]>),
        line: &str,
    ) -> Result<(String, bool)> {
        let mut args: Vec<&str> = line.split_ascii_whitespace().collect();
        let (target_dim, dim_prefixed) = match args.first().and_then(|s| s.strip_prefix('@')) {
            Some(raw) => {
                let parsed = resolve_dim(raw)?;
                args.remove(0);
                (parsed, true)
            }
            None => (dim.to_owned(), false),
        };
        let pass = |s: &mut Self, text: String| -> Result<(String, bool)> {
            s.state.apply(player, &text).map_err(|e| anyhow!(e))?;
            Ok(("ok".to_owned(), true))
        };
        match args.as_slice() {
            ["add", name @ ..] => {
                anyhow::ensure!(!dim_prefixed, "add cannot target another dimension");
                let raw = at.context("position unknown")?;
                let [x, y, z] = floor_pos(raw).context("waypoint coordinates out of range")?;
                let out = self
                    .state
                    .apply(
                        player,
                        &format!("@{dim} add {x} {y} {z} {}", name.join(" ")),
                    )
                    .map_err(|e| anyhow!(e))?;
                let id = u32::from_le_bytes(out.try_into().map_err(|_| anyhow!("bad id"))?);
                Ok((format!("waypoint #{id} at {x} {y} {z}"), true))
            }
            // 地图上点出来的路标：位置由客户端给，只影响发令人自己的标记。
            ["at", rest @ ..] => pass(self, format!("@{target_dim} add {}", rest.join(" "))),
            ["remove", name @ ..] => pass(
                self,
                format!("@{target_dim} remove_name {}", name.join(" ")),
            ),
            ["list"] => {
                let rows = self.state.entries(player, &target_dim);
                let lines = rows
                    .iter()
                    .map(|e| row(e.wp.id, e.wp, e.meta.enabled))
                    .collect();
                Ok((fit(lines), false))
            }
            ["shared"] => {
                let rows = self.state.team_entries(&mates_of(player), &target_dim);
                let lines = rows
                    .iter()
                    .map(|(p, e)| format!("player {p} {}", row(e.wp.id, e.wp, e.meta.enabled)))
                    .collect();
                Ok((fit(lines), false))
            }
            ["death_history", on] => {
                anyhow::ensure!(!dim_prefixed, "death_history is per player");
                let keep = match *on {
                    "0" => false,
                    "1" => true,
                    _ => anyhow::bail!("death_history expects 0 or 1"),
                };
                self.keep_death_history.insert(player, keep);
                Ok(("ok".to_owned(), false))
            }
            [op, rest @ ..] => pass(self, format!("@{target_dim} {op} {}", rest.join(" "))),
            [] => Err(anyhow!("empty waypoint command")),
        }
    }
}

/// 将标准维度标识（`ns:name`）或磁盘名（`ns-name`）规范为标准维度标识。
fn resolve_dim(raw: &str) -> Result<String> {
    let text = if raw.contains(':') {
        raw.to_owned()
    } else {
        raw.replacen('-', ":", 1)
    };
    DimensionId::parse(&text)
        .map(|id| id.as_str().to_owned())
        .map_err(|e| anyhow!(e))
}

pub(super) fn floor_pos(at: [f64; 3]) -> Option<[Coord; 3]> {
    let x = mw_world::floor_to_coord(at[0])?;
    let y = mw_world::floor_to_coord(at[1])?;
    let z = mw_world::floor_to_coord(at[2])?;
    mw_world::in_horizontal_bounds(x, z).then_some([x, y, z])
}

fn row(id: u32, wp: &mw_items::tools_map_waypoints::Waypoint, enabled: bool) -> String {
    let (x, y, z) = wp.pos;
    let mut s = format!("#{id} {} {x} {y} {z}", wp.name);
    for (on, tag) in [(wp.beam, " beam"), (wp.team, " team"), (!enabled, " off")] {
        if on {
            s.push_str(tag);
        }
    }
    s
}

/// `/waypoint`：只改发令玩家自己的路标。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    line: &str,
) -> Result<ServerCommandReceipt> {
    let at = st.player_feet(player);
    let dim = st.route.dims.current(player).dim.as_str().to_owned();
    let w = st
        .packs
        .waypoints
        .as_mut()
        .context("waypoints are not enabled")?;
    let (message, changed) = w.run((player.0, &dim, at), line)?;
    w.rev += u64::from(changed);
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: w.rev,
        chunk: None,
        message,
    })
}
