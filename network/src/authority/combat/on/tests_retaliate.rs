//! 反震护盾、荆棘甲壳在服务端受击路径上的效果。

use super::tests_knockback::make_authority;
use crate::authority::state::AuthorityState;
use mw_items::enchant::{EnchantData, EnchantEntry};
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_vitals::{DamageSource, VitalsRec};
use mw_session::PlayerId;
use std::sync::Arc;

/// 穿一件带 `ench` 铭刻的铁胸甲的玩家，身边两格有一只敌怪。
fn wearing(ench: &[(&str, u8)]) -> (AuthorityState, Arc<ItemRegistry>, PlayerId, u64) {
    let (mut st, p, _, mob, _) = make_authority();
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let (items, recipes) = (Arc::new(items), Arc::new(recipes));
    st.players = crate::authority::players::Players::new(items.clone(), recipes);
    let at = st.wildlife.actor_record(mob).unwrap().pose.pos_mm;
    let feet = [
        at[0] as f64 / 1_000.0 - 2.0,
        at[1] as f64 / 1_000.0,
        at[2] as f64 / 1_000.0,
    ];
    st.admit_player(p, None, feet, 0);
    let rec = VitalsRec::fresh(st.life.vitals.state.config());
    st.life.vitals.state.insert(p.0, rec, 0);
    let mut data = EnchantData {
        version: 1,
        imprints_used: 0,
        entries: ench
            .iter()
            .map(|(id, lv)| EnchantEntry::new(*id, *lv))
            .collect(),
        trailing: Vec::new(),
    };
    data.sort_entries();
    let id = items.id("iron_chestplate").unwrap();
    let chest = items
        .with_enchant(ItemStack::new(id, 1), Some(&data))
        .unwrap();
    let mut core = st.players.state.core(p.0).unwrap().clone();
    core.active_mut().armor.set(1, Some(chest));
    st.players.state.insert(p.0, core, 0);
    (st, items, p, mob)
}

fn mob_health_and_speed(st: &AuthorityState, mob: u64) -> (u32, i32) {
    let health = st
        .combat
        .as_ref()
        .unwrap()
        .host
        .view()
        .enemies
        .get(&mob)
        .map(|e| e.fighter.hp);
    let pose = st.wildlife.actor_record(mob).unwrap().pose;
    (health.unwrap_or(u32::MAX), pose.vel_mm_s[0])
}

#[test]
fn shock_ward_pushes_the_attacker_away() {
    let (mut st, _, p, mob) = wearing(&[("shock_ward", 1)]);
    st.hurt(p, 4, DamageSource::Mob(u32::try_from(mob).unwrap()))
        .unwrap();
    assert!(mob_health_and_speed(&st, mob).1 > 0, "敌怪应被推离玩家");
}

#[test]
fn thorn_shell_pricks_only_the_attacker_and_respects_cooldown() {
    let (mut st, _, p, mob) = wearing(&[("thorn_shell", 2)]);
    let cause = DamageSource::Mob(u32::try_from(mob).unwrap());
    st.hurt(p, 4, cause).unwrap();
    let (hp, speed) = mob_health_and_speed(&st, mob);
    assert_eq!(speed, 0, "荆棘甲壳不推人");
    assert_eq!(hp, mw_mod_combat::host::BASE_MOB_HP - 2);
    st.armor_retaliate(p, 4, cause);
    assert_eq!(mob_health_and_speed(&st, mob).0, hp, "冷却内不再反伤");
}

#[test]
fn thorn_and_shock_together_add_a_pulse() {
    let (mut st, _, p, mob) = wearing(&[("shock_ward", 1), ("thorn_shell", 1)]);
    st.hurt(p, 4, DamageSource::Mob(u32::try_from(mob).unwrap()))
        .unwrap();
    // 荆棘 1 点，震荡脉冲是受击 4 点的三成（至少 1 点）。
    let hp = mob_health_and_speed(&st, mob).0;
    assert_eq!(hp, mw_mod_combat::host::BASE_MOB_HP - 2);
}
