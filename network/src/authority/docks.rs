//! `/dock`：列出本维度的巨构停靠点；`/dock 序号` 传送过去。创造身份随时可去，生存身份要求巨构通电。

use super::state::AuthorityState;
use super::{ServerCommandOutcome, ServerCommandReceipt};
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;

pub(super) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    pick: Option<u32>,
) -> Result<ServerCommandReceipt> {
    st.sync_factory()?;
    let spots = st
        .factory
        .as_ref()
        .map_or_else(Vec::new, |f| f.dock_spots());
    let (revision, message) = match pick {
        None if spots.is_empty() => (
            st.server.srv_world.teleport_revision,
            "没有停靠点。".to_owned(),
        ),
        None => {
            let lines: Vec<_> = spots
                .iter()
                .zip(1..)
                .map(|(d, n)| {
                    let [x, y, z] = d.cell;
                    let off = if d.powered { "" } else { "，未通电" };
                    format!(
                        "{n}. {}（{x} {y} {z}{off}）",
                        name(d.name_key().unwrap_or_default())
                    )
                })
                .collect();
            let message = format!("停靠点（/dock 序号 传送）：{}", lines.join("；"));
            (st.server.srv_world.teleport_revision, message)
        }
        Some(n) => {
            let spot = (n as usize)
                .checked_sub(1)
                .and_then(|i| spots.get(i))
                .context("no such dock")?;
            ensure!(spot.powered || st.creative(player), "dock is not powered");
            let [x, y, z] = spot.cell;
            let feet = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            let revision = st
                .server
                .srv_world
                .teleport_revision
                .checked_add(1)
                .context("teleport revision exhausted")?;
            super::presence::arrive(st, player, feet)?;
            st.server.srv_world.teleport_revision = revision;
            (
                revision,
                format!("已到{}。", name(spot.name_key().unwrap_or_default())),
            )
        }
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision,
        chunk: None,
        message,
    })
}

fn name(key: &str) -> &str {
    match key {
        "structure.dock.star_forge_platform" => "地面平台",
        "structure.dock.star_forge_ring_bridge" => "登环桥",
        other => other,
    }
}
