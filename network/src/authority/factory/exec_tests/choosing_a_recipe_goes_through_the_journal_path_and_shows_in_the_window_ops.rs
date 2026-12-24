//! 从 `exec_tests` 拆出：`choosing_a_recipe_goes_through_the_journal_path_and_shows_in_the_window`、`withdrawing_gives_the_input_stock_back_and_never_more_than_is_there`、`crank_usable` 等。

use super::*;

#[test]
fn choosing_a_recipe_goes_through_the_journal_path_and_shows_in_the_window() {
    use mw_mod_factory::recipe_item;
    let mut st = state(1);
    let window = |st: &AuthorityState| {
        st.factory
            .as_ref()
            .unwrap()
            .window([POS.x, POS.y, POS.z])
            .unwrap()
    };
    let first = window(&st).recipes.first().expect("破碎机有配方").id;
    assert_eq!(window(&st).choice, None);
    let receipt = send(
        &mut st,
        1,
        &cmd(Kind::Choose, &recipe_item(Some(first)), 1, 0),
    )
    .unwrap();
    assert_eq!(receipt.revision, 1);
    assert_eq!(window(&st).choice, Some(first));
    // 不属于这台机器的配方整条拒绝，修订不变。
    assert!(send(
        &mut st,
        2,
        &cmd(Kind::Choose, &recipe_item(Some(u32::MAX)), 1, 0)
    )
    .is_err());
    assert_eq!(st.factory.as_ref().unwrap().rev(), 1);
    assert_eq!(window(&st).choice, Some(first));
    send(&mut st, 3, &cmd(Kind::Choose, &recipe_item(None), 1, 0)).unwrap();
    assert_eq!(window(&st).choice, None);
}

#[test]
fn withdrawing_gives_the_input_stock_back_and_never_more_than_is_there() {
    let mut st = state(10);
    send(&mut st, 1, &cmd(Kind::Insert, "copper_ore", 4, 0)).unwrap();
    let in_machine = ore_in_machine(st.factory.as_mut().unwrap());
    assert!(in_machine > 0);
    send(&mut st, 2, &cmd(Kind::Withdraw, "copper_ore", 100, 0)).unwrap();
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 0);
    assert_eq!(in_bag(&st), 10, "一件不多一件不少");
    assert!(
        send(&mut st, 3, &cmd(Kind::Withdraw, "copper_ore", 1, 0)).is_err(),
        "没有存货了"
    );
}

/// 测试用处理者：认领机器所在格，使用一次往输入口塞一个铜矿。
pub(super) fn crank_usable(_: &mw_factory_host::Industry, cell: mw_world::BlockPos) -> bool {
    cell == POS
}

pub(super) fn crank_act(shop: &mut mw_factory_host::Industry, cell: mw_world::BlockPos) -> bool {
    let id = shop.items().id("copper_ore").unwrap().0;
    let moved = shop.with_machine(cell, |m| m.input.insert(id, 1));
    shop.set_notice(mw_mod_factory::REMOTE_PAIRED);
    moved.is_some_and(|n| n > 0)
}

#[test]
fn using_a_block_runs_its_handler_through_the_journal_and_unclaimed_blocks_are_refused() {
    let mut st = state(1);
    let use_cmd = || cmd(Kind::Use, mw_mod_factory::USE_ITEM, 1, 0);
    // 没有处理者认领：整条拒绝，修订不动。
    assert!(send(&mut st, 1, &use_cmd()).is_err());
    assert_eq!(st.factory.as_ref().unwrap().rev(), 0);
    st.factory
        .as_mut()
        .unwrap()
        .state_mut()
        .industry
        .register_use(mw_factory_host::UseHandler {
            usable: crank_usable,
            act: crank_act,
        });
    let receipt = send(&mut st, 2, &use_cmd()).unwrap();
    assert_eq!(receipt.revision, 1);
    // 处理者留下的提示编码随回执带给客户端。
    assert_eq!(
        receipt.placements,
        mw_mod_factory::use_notice_code(mw_mod_factory::REMOTE_PAIRED)
    );
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 1);
    send(&mut st, 3, &use_cmd()).unwrap();
    assert_eq!(ore_in_machine(st.factory.as_mut().unwrap()), 2);
    // 使用不动背包。
    assert_eq!(in_bag(&st), 1);
}
