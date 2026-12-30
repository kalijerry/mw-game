//! `/locate` 与 `/difficulty` 服务端执行逻辑及解析/定位单元测试；随存档保存的世界规则。

use super::{ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::srv_cmd_parse::ServerWorldState;
use crate::authority::state::AuthorityState;
use anyhow::{Context, Result};
use mw_cheats::{
    decode_fallen_players, encode_fallen_players, Difficulty, LocateTarget, WorldOptions,
    GAMERULES_DOMAIN, HARDCORE_FALLEN_DOMAIN, WORLD_OPTIONS_DOMAIN, WORLD_OPTIONS_META_KEY,
};
use mw_coord::Coord;
use mw_hamlet::sites_in;
use mw_mainline::{sanctum_anchor, sanctum_bearing};
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_worldgen::terrain::LayeredTerrain;

const VILLAGE_SEARCH_RADIUS: Coord = 1280;

/// 旧版死亡不掉落存档域（仅在缺少统一规则域时迁移读取）。
const KEEP_INVENTORY_DOMAIN: &str = "authority-keep-inventory";

impl ServerWorldState {
    pub(in crate::authority) fn keeps_inventory(&self) -> bool {
        self.gamerules.keep_inventory
    }

    /// 开服时读回随存档保存的规则；缺少规则域时使用安全默认值并兼容旧版 `authority-keep-inventory`。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn load_rules(self, store: &mut dyn StateStore) -> Result<Self> {
        self.load_rules_with_meta(store, None)
    }

    /// 同 [`Self::load_rules`]，缺少存档域时优先读建档元信息里的初始规则，再兼容旧版域。
    pub(in crate::authority) fn load(
        plan: &mw_runtime::PackPlan,
        store: &mut dyn StateStore,
        records: &std::collections::BTreeMap<String, String>,
    ) -> Result<Self> {
        let meta = records
            .get(mw_cheats::GAMERULES_META_KEY)
            .map(String::as_str);
        let opts_meta = records.get(WORLD_OPTIONS_META_KEY).map(String::as_str);
        let mut s = Self::for_plan(plan).load_rules_with_meta(store, meta)?;
        s.load_world_options(store, opts_meta)?;
        Ok(s)
    }

    /// 读取持久化的世界选项与极限已阵亡玩家集合；缺省时回退建档元数据。
    pub(in crate::authority) fn load_world_options(
        &mut self,
        store: &mut dyn StateStore,
        meta_opts: Option<&str>,
    ) -> Result<()> {
        if let Some(bytes) = store.read_state(WORLD_OPTIONS_DOMAIN)? {
            self.world_options = WorldOptions::from_bytes(&bytes).map_err(anyhow::Error::msg)?;
        } else if let Some(text) = meta_opts {
            self.world_options = WorldOptions::decode_text(text).map_err(anyhow::Error::msg)?;
        }
        if let Some(bytes) = store.read_state(HARDCORE_FALLEN_DOMAIN)? {
            self.hardcore_fallen = decode_fallen_players(&bytes).map_err(anyhow::Error::msg)?;
        }
        self.difficulty = self.world_options.effective_difficulty();
        Ok(())
    }

    /// 同 [`Self::load_rules`]，缺少存档域时优先读建档元信息里的初始规则，再兼容旧版域。
    pub(in crate::authority) fn load_rules_with_meta(
        mut self,
        store: &mut dyn StateStore,
        meta_rules: Option<&str>,
    ) -> Result<Self> {
        if let Some(bytes) = store.read_state(GAMERULES_DOMAIN)? {
            self.gamerules =
                mw_cheats::Gamerules::from_bytes(&bytes).map_err(anyhow::Error::msg)?;
            return Ok(self);
        }
        self.gamerules = match meta_rules {
            Some(text) => mw_cheats::Gamerules::decode_text(text).map_err(anyhow::Error::msg)?,
            None => mw_cheats::Gamerules::default(),
        };
        match store.read_state(KEEP_INVENTORY_DOMAIN)?.as_deref() {
            None => {}
            Some([0]) => self.gamerules.keep_inventory = false,
            Some([1]) => self.gamerules.keep_inventory = true,
            Some(_) => anyhow::bail!("bad keep-inventory rule in save"),
        }
        Ok(self)
    }

    /// 与世界同一批次写出规则、世界选项（含 `/difficulty`）与极限阵亡集合。
    pub(in crate::authority) fn save_rules(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(GAMERULES_DOMAIN, &self.gamerules.to_bytes())?;
        store.write_state(WORLD_OPTIONS_DOMAIN, &self.world_options.to_bytes())?;
        if !self.hardcore_fallen.is_empty() {
            store.write_state(
                HARDCORE_FALLEN_DOMAIN,
                &encode_fallen_players(&self.hardcore_fallen),
            )?;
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
        None => {
            let suffix = if st.server.srv_world.world_options.hardcore {
                " (hardcore)"
            } else {
                ""
            };
            (
                st.server.srv_world.difficulty_revision,
                format!(
                    "difficulty is {}{suffix}",
                    st.server.srv_world.difficulty.word()
                ),
            )
        }
        Some(next) => {
            st.server
                .srv_world
                .world_options
                .set_difficulty(next)
                .map_err(anyhow::Error::msg)?;
            let rev = st
                .server
                .srv_world
                .difficulty_revision
                .checked_add(1)
                .context("difficulty revision exhausted")?;
            st.server.srv_world.difficulty =
                st.server.srv_world.world_options.effective_difficulty();
            st.server.srv_world.difficulty_revision = rev;
            // 同一模拟刻内切回其他难度，也不补扣切入和平前的伤害。
            if st.server.srv_world.peaceful() {
                drop(st.take_all_mob_hits());
            }
            (
                rev,
                format!(
                    "difficulty set to {}",
                    st.server.srv_world.difficulty.word()
                ),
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
