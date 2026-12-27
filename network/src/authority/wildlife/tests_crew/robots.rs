//! 工程仓里放机器人：联机时也多出单位，大家都看得见；机器人留在仓里不会被当料用掉。

use super::*;
use crate::authority::{chests::ChestHost, pack_wire};
use mw_crew::{BUILDER_ITEM, CARRIER_ITEM, TRUCKS};
use mw_runtime::PackPlan;

/// 工程仓换成认得工厂成品的那张物品表，和真服务器一样从玩法包装配。
pub(super) fn know_factory_goods(st: &mut AuthorityState) {
    let ordered = mw_packs::builtin().manifests();
    let items = pack_wire::build(&PackPlan { ordered }).unwrap().0;
    st.chests = ChestHost::new(Arc::new(items));
    let empty = Chest::from_slots(vec![None; SLOTS], st.chests.items().clone());
    st.chests.containers.insert(DEPOT_AT, empty);
}

#[test]
fn robots_in_the_depot_join_the_crew() {
    let mut st = host(1);
    know_factory_goods(&mut st);
    put_stock(&mut st, CARRIER_ITEM, 2);
    put_stock(&mut st, BUILDER_ITEM, 1);
    send(&mut st, P, 1, work([0, 6], [15, 15], Job::Dig(3))).unwrap();
    run(&mut st, 40);
    assert_eq!(units(&st), (DRONES + 2, TRUCKS + 1));
    run_out(&mut st, P, 12_000);
    run(&mut st, 40);
    assert_eq!(units(&st), (0, 0), "做完收工");
    assert_eq!((stock(&st, CARRIER_ITEM), stock(&st, BUILDER_ITEM)), (2, 1));
}
