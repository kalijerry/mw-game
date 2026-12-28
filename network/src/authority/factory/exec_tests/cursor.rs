//! 带鼠标标志的放入与取回：物品在鼠标上和机器之间走，不经过背包。

use super::*;
use mw_mod_factory::HAND;

fn hand(kind: Kind, count: u32) -> AuthorityCommand {
    AuthorityCommand::Factory {
        pos: [POS.x, POS.y, POS.z],
        kind: kind.code() | HAND,
        item: "copper_ore".into(),
        count,
        expect_rev: 0,
    }
}

fn held(st: &AuthorityState) -> u32 {
    let core = st.players.core(ME).unwrap();
    core.active().cursor.0.map_or(0, |s| s.count)
}

#[test]
fn goods_move_between_the_cursor_and_the_machine() {
    let mut st = state(10);
    // 空手放不了东西进机器。
    assert!(send(&mut st, 1, &hand(Kind::Insert, 1)).is_err());
    send(&mut st, 2, &cmd(Kind::Insert, "copper_ore", 4, 0)).unwrap();
    // 右键机器里的一堆：一半到鼠标上，背包不动。
    send(&mut st, 3, &hand(Kind::Withdraw, 2)).unwrap();
    assert_eq!((held(&st), in_bag(&st)), (2, 6));
    // 拿着时右键放一个回去。
    send(&mut st, 4, &hand(Kind::Insert, 1)).unwrap();
    assert_eq!((held(&st), in_bag(&st)), (1, 6));
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 3);
}

#[test]
fn the_cursor_flag_is_refused_on_commands_that_move_nothing() {
    let choose = AuthorityCommand::Factory {
        pos: [POS.x, POS.y, POS.z],
        kind: Kind::Choose.code() | HAND,
        item: "recipe:auto".into(),
        count: 1,
        expect_rev: 0,
    };
    assert!(AuthorityCommand::decode(&choose.encode().unwrap()).is_err());
    let take = hand(Kind::Take, 1);
    assert_eq!(
        AuthorityCommand::decode(&take.encode().unwrap()).unwrap(),
        take
    );
}
