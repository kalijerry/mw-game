//! `/locate` 与 `/difficulty` 服务端执行逻辑及解析/定位单元测试；随存档保存的世界规则。

use super::{ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::srv_cmd_parse::ServerWorldState;
use crate::authority::state::AuthorityState;
use anyhow::{Context, Result};
use mw_cheats::{Difficulty, LocateTarget};
use mw_coord::Coord;
use mw_hamlet::sites_in;
use mw_mainline::{sanctum_anchor, sanctum_bearing};
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_worldgen::terrain::LayeredTerrain;

const VILLAGE_SEARCH_RADIUS: Coord = 1280;

/// 死亡不掉落的存档域：一个字节，0 关 1 开。
const KEEP_INVENTORY_DOMAIN: &str = "authority-keep-inventory";

impl ServerWorldState {
    pub(in crate::authority) fn keeps_inventory(&self) -> bool {
        self.keep_inventory == Some(true)
    }

    /// 开服时读回随存档保存的规则；内容认不得就拒绝开服，免得悄悄按默认掉落。
    pub(in crate::authority) fn load_rules(mut self, store: &mut dyn StateStore) -> Result<Self> {
        self.keep_inventory = match store.read_state(KEEP_INVENTORY_DOMAIN)?.as_deref() {
            None => None,
            Some([0]) => Some(false),
            Some([1]) => Some(true),
            Some(_) => anyhow::bail!("bad keep-inventory rule in save"),
        };
        Ok(self)
    }

    /// 与世界同一批次写出。
    pub(in crate::authority) fn save_rules(&self, store: &mut dyn StateStore) -> Result<()> {
        if let Some(on) = self.keep_inventory {
            store.write_state(KEEP_INVENTORY_DOMAIN, &[u8::from(on)])?;
        }
        Ok(())
    }
}

/// `/shell [威力]`。
pub(super) fn parse_shell(args: &[&str]) -> Result<super::ServerCommand> {
    let power = match args {
        [] => crate::authority::exec_deck::plate::SHELL_POWER,
        [n] => n.parse().context("usage: /shell [1-10]")?,
        _ => anyhow::bail!("usage: /shell [1-10]"),
    };
    anyhow::ensure!((1..=10).contains(&power), "usage: /shell [1-10]");
    Ok(super::ServerCommand::Shell(power))
}

pub(in crate::authority) fn run_locate(
    st: &AuthorityState,
    player: PlayerId,
    target: LocateTarget,
) -> Result<ServerCommandReceipt> {
    let feet = st.player_feet(player).unwrap_or([0.0, 0.0, 0.0]);
    let player_pos = [
        feet[0].floor() as Coord,
        feet[1].floor() as Coord,
        feet[2].floor() as Coord,
    ];
    let message = match target {
        LocateTarget::Sanctum => {
            let anchor = sanctum_anchor(st.server.world_info.0);
            let bearing = sanctum_bearing(player_pos, anchor);
            format!(
                "终境圣所方位：{}（目标坐标层 y={}）",
                bearing.format_hint(),
                anchor[1]
            )
        }
        LocateTarget::Village => {
            let seed = st.server.world_info.0;
            let terrain = LayeredTerrain::default();
            let min = [
                player_pos[0].saturating_sub(VILLAGE_SEARCH_RADIUS),
                player_pos[2].saturating_sub(VILLAGE_SEARCH_RADIUS),
            ];
            let max = [
                player_pos[0].saturating_add(VILLAGE_SEARCH_RADIUS),
                player_pos[2].saturating_add(VILLAGE_SEARCH_RADIUS),
            ];
            let nearest = sites_in(seed, &terrain, min, max)
                .into_iter()
                .min_by_key(|site| {
                    let dx = (site.x as i128) - (player_pos[0] as i128);
                    let dz = (site.z as i128) - (player_pos[2] as i128);
                    dx * dx + dz * dz
                });
            match nearest {
                Some(site) => {
                    let bearing = sanctum_bearing(
                        player_pos,
                        [site.x as Coord, site.y as Coord, site.z as Coord],
                    );
                    format!(
                        "最近自然小村方位：{}（坐标 {} {} {}）",
                        bearing.format_hint(),
                        site.x,
                        site.y,
                        site.z
                    )
                }
                None => format!(
                    "附近 {} 格内未发现自然小村，请尝试 /locate sanctum",
                    VILLAGE_SEARCH_RADIUS
                ),
            }
        }
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: 0,
        chunk: None,
        message,
    })
}

pub(in crate::authority) fn run_difficulty(
    st: &mut AuthorityState,
    difficulty: Option<Difficulty>,
) -> Result<ServerCommandReceipt> {
    let (revision, message) = match difficulty {
        None => (
            st.server.srv_world.difficulty_revision,
            format!("difficulty is {}", st.server.srv_world.difficulty.word()),
        ),
        Some(next) => {
            let rev = st
                .server
                .srv_world
                .difficulty_revision
                .checked_add(1)
                .context("difficulty revision exhausted")?;
            st.server.srv_world.difficulty = next;
            st.server.srv_world.difficulty_revision = rev;
            // 同一模拟刻内切回其他难度，也不补扣切入和平前的伤害。
            if st.server.srv_world.peaceful() {
                drop(st.take_all_mob_hits());
            }
            (rev, format!("difficulty set to {}", next.word()))
        }
    };
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision,
        chunk: None,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::super::ServerCommand;
    use crate::authority::grants::CommandPerm;
    use mw_cheats::{Difficulty, LocateTarget};

    #[test]
    fn locate_command_parses_and_uses_player_perm() {
        let sanctum = ServerCommand::parse("/locate sanctum").unwrap();
        assert_eq!(sanctum, ServerCommand::Locate(LocateTarget::Sanctum));
        assert_eq!(sanctum.required_perm(), CommandPerm::Player);

        let village = ServerCommand::parse("/locate village").unwrap();
        assert_eq!(village, ServerCommand::Locate(LocateTarget::Village));
        assert_eq!(village.required_perm(), CommandPerm::Player);

        assert!(ServerCommand::parse("/locate").is_err());
        assert!(ServerCommand::parse("/locate fortress").is_err());
    }

    #[test]
    fn difficulty_command_parses_and_splits_query_vs_set_perms() {
        let query = ServerCommand::parse("/difficulty").unwrap();
        assert_eq!(query, ServerCommand::Difficulty(None));
        assert_eq!(query.required_perm(), CommandPerm::Player);

        for (word, expected) in [
            ("peaceful", Difficulty::Peaceful),
            ("easy", Difficulty::Easy),
            ("normal", Difficulty::Normal),
            ("hard", Difficulty::Hard),
        ] {
            let cmd = ServerCommand::parse(&format!("/difficulty {word}")).unwrap();
            assert_eq!(cmd, ServerCommand::Difficulty(Some(expected)));
            assert_eq!(cmd.required_perm(), CommandPerm::Creative);
        }

        assert!(ServerCommand::parse("/difficulty extreme").is_err());
        assert!(ServerCommand::parse("/difficulty easy normal").is_err());
    }
}
