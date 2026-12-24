//! 召唤出来的敌怪按自己的种类进战斗记录。

use super::tests_knockback::make_authority;
use mw_mod_combat::host::MOB_KINDS;

#[test]
fn a_summoned_mob_keeps_its_own_kind() {
    let (mut st, _, _, first, _) = make_authority();
    let at = st.wildlife.actor_record(first).unwrap().pose.pos_mm;
    let summoned: Vec<_> = MOB_KINDS
        .iter()
        .map(|kind| (kind, st.wildlife.summon(kind, at, None).unwrap()))
        .collect();
    st.step_combat().unwrap();
    let enemies = &st.combat.as_ref().unwrap().host.view().enemies;
    for (kind, id) in summoned {
        assert_eq!(&enemies[&id].kind, kind);
    }
}
