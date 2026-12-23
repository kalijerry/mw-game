//! 服务端射箭：扣箭出手，箭飞到敌怪身上扣血。

use super::tests_knockback::make_authority;
use crate::authority::command::AuthorityCommand;
use crate::authority::state::AuthorityState;
use mw_mod_combat::host::{ArrowTier, ARROW_KIND, BASE_MOB_HP};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};

fn give(st: &mut AuthorityState, me: PlayerId, key: &str, count: u32) {
    let snap = st.players.snap(me, st.player_position(me));
    let intent = Intent {
        player: me.0,
        expect_rev: None,
        op: Op::Give {
            key: ResKey::plain(key.to_owned()),
            count,
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).expect("item exists");
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).unwrap();
    st.players.commit_stage(stage, 0);
}

#[test]
fn a_full_draw_takes_one_arrow_and_hits_the_mob_in_front() {
    let (mut st, me, ticket, mob, _) = make_authority();
    give(&mut st, me, "bow", 1);
    give(&mut st, me, "arrow_flint", 2);
    // 敌怪在正东 1.5 格，与玩家同高。
    let cmd = AuthorityCommand::Shoot {
        dir: [1_000, -200, 0],
        held_ms: 1_000,
    };
    let who = (me, OpId(1), 0, Digest(0));
    super::arrows::shoot(&mut st, &ticket, who, &cmd).expect("射得出去");
    assert_eq!(st.wildlife.active_of(ARROW_KIND).len(), 1);
    let again = (me, OpId(2), 0, Digest(0));
    assert!(
        super::arrows::shoot(&mut st, &ticket, again, &cmd).is_err(),
        "间隔未到"
    );

    st.step_arrows(200).unwrap();
    assert!(st.wildlife.active_of(ARROW_KIND).is_empty());
    let host = &st.combat.as_ref().unwrap().host;
    let hp = host.view().enemies[&mob].fighter.hp;
    assert_eq!(hp, BASE_MOB_HP - ArrowTier::Flint.damage());
}
