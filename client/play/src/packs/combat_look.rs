//! 准星指着敌怪或工作犬时显示的几行：名字、精英、生命与驯服进度。

use crate::look_extra::LookLine;
use crate::packs::combat_data::{
    HOUND_KIND, MOB_ARCHER_KIND, MOB_BLINKER_KIND, MOB_KINDS, MOB_SHOCKER_KIND,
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
            let title = crate::i18n::tr(match (kind_name, mob.elite.is_some()) {
                (MOB_BLINKER_KIND, true) => "play.combat.elite_blinker",
                (MOB_BLINKER_KIND, false) => "play.combat.blinker",
                (MOB_SHOCKER_KIND, true) => "play.combat.elite_shocker",
                (MOB_SHOCKER_KIND, false) => "play.combat.shocker",
                (MOB_ARCHER_KIND, true) => "play.combat.elite_archer",
                (MOB_ARCHER_KIND, false) => "play.combat.archer",
                (_, true) => "play.combat.elite_wanderer",
                (_, false) => "play.combat.wanderer",
            });
            let (hp_s, max_s) = (mob.fighter.hp.to_string(), mob.fighter.max_hp.to_string());
            vec![
                LookLine::brief(title),
                LookLine::brief(crate::i18n::tr_args(
                    "play.combat.hp",
                    &[("hp", &hp_s), ("max", &max_s)],
                )),
            ]
        }
        None => vec![LookLine::brief(crate::i18n::tr("play.combat.wanderer"))],
    }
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
    let name = crate::i18n::tr(match kind_name {
        MOB_BLINKER_KIND => "play.combat.elite_blinker",
        MOB_SHOCKER_KIND => "play.combat.elite_shocker",
        MOB_ARCHER_KIND => "play.combat.elite_archer",
        _ => "play.combat.elite_wanderer",
    });
    Some(crate::combat_hud::EliteTargetView {
        name,
        affixes: elite.affixes.iter().map(|a| a.id().to_owned()).collect(),
        hp: mob.fighter.hp,
        max_hp: mob.fighter.max_hp,
    })
}
