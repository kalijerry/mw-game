//! 发射器面向实体/玩家的物品行为：喷溅与滞留药水结算、给相邻玩家穿戴护甲。

use crate::authority::handoff::Ledger;
use crate::authority::life_tick::potion_cloud::SPLASH_EFFECT_RADIUS;
use crate::authority::state::AuthorityState;
use crate::authority::writers::EMITTER;
use anyhow::Result;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_journal::Handoff;
use mw_mod_containers::dispenser::take_one_stage;
use mw_mod_player::Op;
use mw_mod_vitals::StatusKind;
use mw_runtime::action::ResKey;
use mw_sandbox::brewing_recipes::{
    BrewBottle, PotionForm, POTION_PAYLOAD_DOMAIN, POTION_PAYLOAD_VERSION,
};
use mw_session::{Digest, OpId, PlayerId};

fn overlaps_front_cell(feet: [f64; 3], front: [Coord; 3]) -> bool {
    let [fx, fy, fz] = front.map(|v| v as f64);
    feet[0] >= fx
        && feet[0] < fx + 1.0
        && feet[2] >= fz
        && feet[2] < fz + 1.0
        && feet[1] < fy + 1.0
        && feet[1] + 1.8 > fy
}

/// 若物品为携带有效载荷的喷溅或滞留药水，在前方中心触发药水效果或生成滞留云雾；
/// 无有效载荷时返回 `Ok(None)` 交由默认掉落分支抛出。
pub(super) fn try_dispense_potion(
    st: &mut AuthorityState,
    at: u64,
    pos: [Coord; 3],
    front: [Coord; 3],
    slot: usize,
    stack: ItemStack,
    key: &str,
) -> Result<Option<bool>> {
    if !matches!(key, "splash_potion" | "lingering_potion") {
        return Ok(None);
    }
    let items = st.chests.items().clone();
    let Some(payload) = items.payload(stack, POTION_PAYLOAD_DOMAIN) else {
        return Ok(None);
    };
    if payload.version != POTION_PAYLOAD_VERSION {
        return Ok(None);
    }
    let Some(BrewBottle::Potion {
        effect,
        amplifier,
        duration_ms,
        form,
        ..
    }) = BrewBottle::decode(&payload.bytes)
    else {
        return Ok(None);
    };
    let Some(status) = StatusKind::from_code(effect) else {
        return Ok(None);
    };
    if !st.emitter_front_open(front) {
        return Ok(Some(false));
    }
    let Some((_, stage)) = take_one_stage(&st.chests.containers, pos, slot) else {
        return Ok(Some(false));
    };
    st.commit_emitter_chest(at, stage)?;
    let center = front.map(|c| c as f64 + 0.5);
    if key == "lingering_potion" || form == PotionForm::Lingering {
        st.spawn_lingering_cloud(center, SPLASH_EFFECT_RADIUS, status, amplifier, duration_ms);
    } else {
        let dim = st.route.cur_dim.as_str().to_owned();
        st.apply_splash_status_potion(
            &dim,
            center,
            SPLASH_EFFECT_RADIUS,
            status,
            amplifier,
            duration_ms,
        );
    }
    Ok(Some(true))
}

/// 若物品为护甲且前方 1 格有对应槽位为空的存活玩家，则在同一交接日志事务内完成穿戴与扣件。
pub(super) fn try_dispense_armor(
    st: &mut AuthorityState,
    at: u64,
    pos: [Coord; 3],
    front: [Coord; 3],
    slot: usize,
    stack: ItemStack,
    res_key: &ResKey,
) -> Result<Option<bool>> {
    if st.chests.items().get(stack.item).armor.is_none() {
        return Ok(None);
    }
    let mut candidates: Vec<u64> = st
        .online_players()
        .into_iter()
        .filter(|&id| {
            st.route.dims.current(PlayerId(id)).dim == st.route.cur_dim
                && !st.spectator(PlayerId(id))
                && !st.life.vitals.rec(id).is_some_and(|r| r.is_dead())
        })
        .filter(|&id| {
            st.player_feet(PlayerId(id))
                .or_else(|| st.players.core(PlayerId(id)).map(|c| c.pose.pos))
                .is_some_and(|feet| overlaps_front_cell(feet, front))
        })
        .collect();
    candidates.sort_unstable();
    for id in candidates {
        let target = PlayerId(id);
        let Ok(player_stage) = st.players.plan(
            target,
            Op::EquipArmor {
                key: res_key.clone(),
            },
            None,
        ) else {
            continue;
        };
        let Some((_, chest_stage)) = take_one_stage(&st.chests.containers, pos, slot) else {
            return Ok(Some(false));
        };
        let (Some(chest_part), Some(player_part)) = (
            st.chest_part(&chest_stage),
            st.player_part(target, &player_stage),
        ) else {
            return Ok(Some(false));
        };
        let op = st.chests.rev() + 1;
        let who = (PlayerId(EMITTER), OpId(op), at, Digest(0));
        st.log_parts(
            Ledger::Server,
            who,
            Handoff::None,
            vec![chest_part, player_part],
            &[],
        )?;
        st.chests.commit(chest_stage, at);
        st.players.commit_player(target, player_stage, at);
        return Ok(Some(true));
    }
    Ok(Some(false))
}
