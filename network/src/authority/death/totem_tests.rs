//! 纯底座宿主中的图腾保护回归。

use crate::authority::death_commit::Hurt;
use crate::authority::life_tick_tests::{host, P};
use crate::authority::state::AuthorityState;
use mw_items::ItemStack;
use mw_mod_diet::Intensity;
use mw_mod_vitals::{DamageSource, StatusKind};

fn hold_totems(st: &mut AuthorityState, main: bool, off: bool) {
    let item = st.players.registry().id("undying_totem").unwrap();
    let stack = ItemStack::new(item, 1);
    let mut core = st.players.state.core(P.0).unwrap().clone();
    let inv = core.active_mut();
    inv.select(2);
    inv.inv.set(0, Some(stack));
    inv.inv.set(2, main.then_some(stack));
    inv.off.set(0, off.then_some(stack));
    st.players.state.insert(P.0, core, 0);
}

#[test]
fn lethal_fall_consumes_only_selected_totem_and_preserves_life() {
    let mut st = host(Intensity::Standard, 1);
    hold_totems(&mut st, true, true);
    assert!(st.apply_status_effect(P, StatusKind::Poison, 0, 10_000));
    assert!(st.apply_status_effect(P, StatusKind::NightVision, 0, 10_000));

    assert_eq!(st.hurt(P, 20, DamageSource::Fall).unwrap(), Hurt::Survived);

    let bag = st.players.state.core(P.0).unwrap().active();
    assert!(bag.held().is_none());
    assert!(bag.inv.get(0).is_some());
    assert!(bag.off_held().is_some());
    let rec = st.life.vitals.rec(P.0).unwrap();
    assert_eq!((rec.health(), rec.death_seq), (1, 0));
    assert!(st.life.vitals.notice(P.0).is_none());
    let effects = rec.effects();
    assert!(!effects.has(StatusKind::Poison));
    assert!(effects.has(StatusKind::NightVision));
    for (kind, amplifier, duration) in [
        (StatusKind::Regeneration, 1, 45_000),
        (StatusKind::Absorption, 1, 5_000),
        (StatusKind::FireResist, 0, 40_000),
    ] {
        assert_eq!(effects.amplifier(kind), Some(amplifier));
        assert_eq!(effects.remaining_ms(kind), duration);
    }
}

#[test]
fn nonlethal_blast_leaves_offhand_totem_and_lethal_blast_consumes_it() {
    let mut st = host(Intensity::Standard, 20);
    hold_totems(&mut st, false, true);
    assert_eq!(
        st.hurt(P, 3, DamageSource::Explosion).unwrap(),
        Hurt::Survived
    );
    assert!(st
        .players
        .state
        .core(P.0)
        .unwrap()
        .active()
        .off_held()
        .is_some());

    // 跨过受击无敌期，测试结算用的环境不提供其他伤害。
    let plan = st
        .plan_tick(P, 1_000, Default::default(), Default::default())
        .unwrap();
    st.commit_hurt(
        plan,
        (P, mw_session::OpId(0), 1_000, mw_session::Digest(0)),
        crate::authority::handoff::Ledger::Server,
        &[],
    )
    .unwrap();
    assert_eq!(
        st.hurt(P, 100, DamageSource::Explosion).unwrap(),
        Hurt::Survived
    );
    let bag = st.players.state.core(P.0).unwrap().active();
    assert!(bag.off_held().is_none());
    assert!(bag.inv.get(0).is_some());
    assert_eq!(st.life.vitals.rec(P.0).unwrap().health(), 1);
}

#[test]
fn lethal_environment_tick_uses_actual_damage_source() {
    let mut st = host(Intensity::Standard, 1);
    hold_totems(&mut st, true, false);
    let lava = mw_mod_vitals::Surroundings {
        in_lava: true,
        ..Default::default()
    };
    let plan = st.plan_tick(P, 1_000, lava, Default::default()).unwrap();
    assert_eq!(plan.cause, DamageSource::Lava);
    assert!(!plan.died);
    assert!(plan.notice.is_none());

    st.server.srv_world.gamerules.keep_inventory = true;
    let void = mw_mod_vitals::Surroundings {
        below_void: true,
        ..Default::default()
    };
    let plan = st.plan_tick(P, 1_000, void, Default::default()).unwrap();
    assert_eq!(plan.cause, DamageSource::Void);
    assert!(plan.died);
    let plan = st.plan_hurt(P, 20, DamageSource::Command).unwrap();
    assert!(plan.died);
}
