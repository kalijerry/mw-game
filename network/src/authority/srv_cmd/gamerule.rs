//! `/gamerule <规则名> [新值]` 服务端解析、执行、权限广播与日志记录。

use super::{ServerCommand, ServerCommandOutcome, ServerCommandReceipt};
use crate::authority::state::AuthorityState;
use anyhow::{bail, Context, Result};
use mw_cheats::{find_rule, RuleValue, RULE_SPECS};
use mw_session::PlayerId;

/// 解析 `/gamerule <规则名> [新值]` 参数；拒绝未知规则名与越界取值。
pub(super) fn parse(args: &[&str]) -> Result<ServerCommand> {
    let (name, raw_val) = match args {
        [] => bail!(
            "usage: /gamerule <rule> [value] ({} rules; use Tab to complete)",
            RULE_SPECS.len()
        ),
        [name] => (*name, None),
        [name, value] => (*name, Some(*value)),
        _ => bail!("usage: /gamerule <rule> [value]"),
    };
    let spec = find_rule(name).with_context(|| format!("unknown gamerule: {name}"))?;
    let value = match raw_val {
        None => None,
        Some(raw) => Some(spec.parse_value(raw).map_err(anyhow::Error::msg)?),
    };
    Ok(ServerCommand::Gamerule {
        rule: spec.name,
        value,
    })
}

/// 查询或修改权威世界规则；修改时立即同步环境时钟开关、广播全体在线玩家并记录服务端日志。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    rule: &'static str,
    value: Option<RuleValue>,
) -> Result<ServerCommandReceipt> {
    match value {
        None => {
            let current = st
                .server
                .srv_world
                .gamerules
                .get(rule)
                .with_context(|| format!("unknown gamerule: {rule}"))?;
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: st.server.srv_world.gamerules_revision,
                chunk: None,
                message: format!("gamerule {rule} = {}", current.format()),
            })
        }
        Some(next) => {
            let canonical = st
                .server
                .srv_world
                .gamerules
                .set(rule, next)
                .map_err(anyhow::Error::msg)?;
            let rev = st
                .server
                .srv_world
                .gamerules_revision
                .checked_add(1)
                .context("gamerules revision exhausted")?;
            st.server.srv_world.gamerules_revision = rev;
            sync_rule_effect(st, canonical, next)?;
            let actor = st
                .grants
                .display_name(player)
                .unwrap_or_else(|| format!("player #{}", player.0));
            let notice = format!("gamerule {canonical} set to {} by {actor}", next.format());
            eprintln!("mw-network: {notice}");
            if let Err(e) = st.online.chat.system_notice(notice.clone()) {
                eprintln!("mw-network: gamerule broadcast skipped: {e:#}");
            }
            Ok(ServerCommandReceipt {
                outcome: ServerCommandOutcome::Applied,
                revision: rev,
                chunk: None,
                message: format!("gamerule {canonical} set to {}", next.format()),
            })
        }
    }
}

/// 立即把影响环境域的规则同步进运行态，保证 `doDaylightCycle` 不暂停 `sim_ms`。
fn sync_rule_effect(st: &mut AuthorityState, rule: &str, value: RuleValue) -> Result<()> {
    match (rule, value) {
        ("doDaylightCycle", RuleValue::Bool(on)) => {
            st.wildlife.set_daylight_cycle(on)?;
        }
        ("doWeatherCycle", RuleValue::Bool(on)) => {
            st.wildlife.set_weather_cycle(on);
        }
        ("randomTickSpeed", RuleValue::Int(speed)) => {
            st.set_random_tick_speed(speed);
        }
        ("locatorBar", _) => {
            st.notify_players_changed();
        }
        _ => {}
    }
    Ok(())
}

/// 供兼容指令 `/keepinventory` 复用统一规则写入、日志与全体播报。
pub(in crate::authority) fn set_keep_inventory(
    st: &mut AuthorityState,
    player: PlayerId,
    on: bool,
) -> Result<()> {
    let _ = run(st, player, "keepInventory", Some(RuleValue::Bool(on)))?;
    Ok(())
}

/// 挖掘非容器方块且关闭 `doTileDrops` 时，清空产生的掉落物写入。
pub(in crate::authority) fn filter_tile_drops(
    st: &AuthorityState,
    action: &mw_actions::Action,
    outcome: &mut mw_actions::Outcome<mw_actions::base::BaseStages>,
) {
    if matches!(action, mw_actions::Action::Break { .. })
        && !st.server.srv_world.gamerules.do_tile_drops
        && outcome.handoff != Some(mw_actions::HandoffKind::BreakContainer)
    {
        outcome.stages.drops = Default::default();
    }
}

/// 汇总环境域读取 `Surroundings` 时受游戏规则影响的覆盖字段。
pub(in crate::authority) fn apply_env_rules(
    st: &AuthorityState,
    env: &mut mw_mod_vitals::Surroundings,
) {
    let gr = &st.server.srv_world.gamerules;
    env.regen = gr.natural_regeneration;
    if !gr.fire_damage {
        env.fire_resist = 100;
    }
    if !gr.drowning_damage {
        env.head_in_water = false;
    }
}

/// 判断某种伤害来源是否被当前游戏规则关闭。
pub(in crate::authority) fn damage_blocked(
    st: &AuthorityState,
    cause: mw_mod_vitals::DamageSource,
) -> bool {
    let gr = &st.server.srv_world.gamerules;
    match cause {
        mw_mod_vitals::DamageSource::Fall => !gr.fall_damage,
        mw_mod_vitals::DamageSource::Fire | mw_mod_vitals::DamageSource::Lava => !gr.fire_damage,
        mw_mod_vitals::DamageSource::Drowning => !gr.drowning_damage,
        _ => false,
    }
}
