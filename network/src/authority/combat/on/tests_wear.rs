//! 服务端近战磨损：打中一下，剑扣一点耐久；伤害按手里的剑算。

use super::attack;
use super::tests_knockback::make_authority;
use crate::authority::command::AuthorityCommand;
use crate::authority::players::Players;
use mw_mod_combat::host::{
    BASE_MOB_HP, COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON, STONE_SWORD_DAMAGE,
};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId};
use std::sync::Arc;

#[test]
fn a_hit_wears_the_sword_and_deals_its_damage() {
    let (mut st, me, ticket, mob, _) = make_authority();
    // 测试状态默认只装基础沙盒，剑在战斗包里，换一张带上它的物品表。
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    catalog
        .append(COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON)
        .unwrap();
    let (items, recipes) = catalog.build().unwrap();
    st.players = Players::new(Arc::new(items), Arc::new(recipes));
    st.players.admit(me, None, [2.0, 5.0, 2.0], 0);
    let snap = st.players.snap(me, st.player_feet(me));
    let intent = Intent {
        player: me.0,
        expect_rev: None,
        op: Op::Give {
            key: ResKey::plain("stone_sword".to_owned()),
            count: 1,
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).expect("item exists");
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).unwrap();
    st.players.commit_stage(stage, 0);

    let cmd = AuthorityCommand::Attack {
        actor_id: mob,
        seen: None,
        at_ms: 0,
    };
    attack::run(&mut st, &ticket, (me, OpId(1), 0, Digest(0)), &cmd).expect("打得中");

    let snap = st.players.snap(me, st.player_feet(me));
    let held = snap.core(me.0).unwrap().active().held().unwrap();
    let (left, max) = snap.registry().tool_durability(held).expect("剑会磨损");
    assert_eq!(left, max - 1);
    let hp = st.combat.as_ref().unwrap().host.view().enemies[&mob]
        .fighter
        .hp;
    assert_eq!(hp, BASE_MOB_HP - STONE_SWORD_DAMAGE);
}
