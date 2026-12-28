//! 准星指着敌怪或工作犬时显示的几行：名字、精英、生命与驯服进度。

use crate::look_extra::LookLine;
use crate::packs::combat_data::{
    HOUND_KIND, MOB_ARCHER_KIND, MOB_BLINKER_KIND, MOB_CRAWLER_KIND, MOB_GLIDER_KIND, MOB_KINDS,
    MOB_SHOCKER_KIND,
};
use mw_mod_combat::host::CombatHost;

/// 不归战斗包管的种类返回空。`host` 还没装入时只有名字。
pub(crate) fn look_lines(
    host: Option<&CombatHost>,
    actor_id: u64,
    kind_name: &str,
) -> Vec<LookLine> {
    if kind_name == HOUND_KIND {
        let hound = host.and_then(|h| h.view().later.hounds.get(&actor_id));
        let state = match hound {
            Some(h) if h.tamed() => crate::i18n::tr("play.combat.hound_state_tamed"),
            Some(h) => crate::i18n::tr_args(
                "play.combat.hound_state_wild",
                &[("n", &h.feeds().to_string())],
            ),
            None => crate::i18n::tr("play.combat.hound_state_unknown"),
        };
        return vec![
            LookLine::brief(crate::i18n::tr("play.combat.hound")),
            LookLine::brief(state),
        ];
    }
    if !MOB_KINDS.contains(&kind_name) {
        return Vec::new();
    }
    match host.and_then(|h| h.view().enemies.get(&actor_id)) {
        Some(mob) => {
            let title = mob_title(kind_name, mob.elite.is_some());
            let (hp_s, max_s) = (mob.fighter.hp.to_string(), mob.fighter.max_hp.to_string());
            vec![
                LookLine::brief(title),
                LookLine::brief(crate::i18n::tr_args(
                    "play.combat.hp",
                    &[("hp", &hp_s), ("max", &max_s)],
                )),
            ]
        }
        None => vec![LookLine::brief(mob_title(kind_name, false))],
    }
}

fn mob_title(kind: &str, elite: bool) -> String {
    crate::i18n::tr(match (kind, elite) {
        (MOB_CRAWLER_KIND, true) => "play.combat.elite_crawler",
        (MOB_CRAWLER_KIND, false) => "play.combat.crawler",
        (MOB_GLIDER_KIND, true) => "play.combat.elite_glider",
        (MOB_GLIDER_KIND, false) => "play.combat.glider",
        (MOB_BLINKER_KIND, true) => "play.combat.elite_blinker",
        (MOB_BLINKER_KIND, false) => "play.combat.blinker",
        (MOB_SHOCKER_KIND, true) => "play.combat.elite_shocker",
        (MOB_SHOCKER_KIND, false) => "play.combat.shocker",
        (MOB_ARCHER_KIND, true) => "play.combat.elite_archer",
        (MOB_ARCHER_KIND, false) => "play.combat.archer",
        (_, true) => "play.combat.elite_wanderer",
        (_, false) => "play.combat.wanderer",
    })
}

/// 若目标为存活精英敌怪，导出战斗 HUD 所需的只读精英血条数据。
pub(crate) fn elite_target(
    host: Option<&CombatHost>,
    actor_id: u64,
    kind_name: &str,
) -> Option<crate::combat_hud::EliteTargetView> {
    if !MOB_KINDS.contains(&kind_name) {
        return None;
    }
    let mob = host?.view().enemies.get(&actor_id)?;
    let elite = mob.elite.as_ref()?;
    let name = mob_title(kind_name, true);
    Some(crate::combat_hud::EliteTargetView {
        name,
        affixes: elite.affixes.iter().map(|a| a.id().to_owned()).collect(),
        hp: mob.fighter.hp,
        max_hp: mob.fighter.max_hp,
    })
}

/// 读取指定玩家的战斗护盾状态 `(当前, 上限, 举盾中, 需松开)`（独立于 `factory` 特性）。
pub(crate) fn shield_status(
    host: Option<&CombatHost>,
    player: u64,
    now_ms: u64,
) -> Option<(u32, u32, bool, bool)> {
    let s = host?.shield_of(player)?;
    Some((
        s.value_at(now_ms),
        s.max(),
        s.is_raised(),
        s.needs_release(),
    ))
}

/// 读取当前活跃的防线试炼波次或首领阶段快照。
pub(crate) fn trial_hud(
    host: Option<&CombatHost>,
    now_ms: u64,
) -> Option<crate::combat_hud::TrialHudPhase> {
    let view = host?.view();
    match view.trial.phase() {
        mw_mod_combat::trial::TrialPhase::Prep { next_at_ms, .. } => {
            Some(crate::combat_hud::TrialHudPhase::Prep {
                remaining_ms: next_at_ms.saturating_sub(now_ms),
            })
        }
        mw_mod_combat::trial::TrialPhase::Wave {
            index,
            total,
            next_at_ms,
            ..
        } => Some(crate::combat_hud::TrialHudPhase::Wave {
            index: *index,
            total: *total,
            remaining_ms: next_at_ms.saturating_sub(now_ms),
        }),
        mw_mod_combat::trial::TrialPhase::Boss {
            boss_id,
            phase,
            affixes,
            enrage_at_ms,
            ..
        } => {
            let (hp, max_hp) = view
                .enemies
                .get(boss_id)
                .map_or((0, 0), |e| (e.fighter.hp, e.fighter.max_hp));
            Some(crate::combat_hud::TrialHudPhase::Boss {
                phase: *phase,
                hp,
                max_hp,
                affixes: affixes.iter().map(|a| a.id().to_owned()).collect(),
                enrage_remaining_ms: enrage_at_ms.saturating_sub(now_ms),
            })
        }
        mw_mod_combat::trial::TrialPhase::Idle
        | mw_mod_combat::trial::TrialPhase::Victory { .. }
        | mw_mod_combat::trial::TrialPhase::Failed { .. } => None,
    }
}

/// 读取已通关的战斗试炼结算摘要（供宿主按 `run_id` 幂等弹窗）。
pub(crate) fn victory_summary(
    host: Option<&CombatHost>,
) -> Option<crate::combat_hud::CombatVictorySummary> {
    let view = host?.view();
    let mw_mod_combat::trial::TrialPhase::Victory {
        run_id,
        at_ms,
        first_clear,
    } = view.trial.phase()
    else {
        return None;
    };
    let reward_items = view
        .trial
        .reward(*run_id)
        .map_or(0, |r| r.items.iter().map(|(_, n)| *n).sum());
    Some(crate::combat_hud::CombatVictorySummary {
        run_id: *run_id,
        first_clear: *first_clear,
        cleared_at_ms: *at_ms,
        kills: view.kills,
        reward_items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_host_returns_empty_combat_hud_queries() {
        assert_eq!(shield_status(None, 1, 0), None);
        assert_eq!(trial_hud(None, 0), None);
        assert_eq!(victory_summary(None), None);
    }
}
