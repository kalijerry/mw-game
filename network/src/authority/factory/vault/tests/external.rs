//! 外接口旁的箱子：终端看得到合计，取的时候盘里不够才动箱子。

use super::*;
use crate::authority::hash_ticket;
use crate::authority::terrain::bulk::group;
use mw_items::ItemStack;
use std::sync::Arc;

fn boxed(st: &AuthorityState) -> u32 {
    let slots = st.chests.containers.get(BOX).unwrap().slots();
    slots.iter().flatten().map(|s| s.count).sum()
}

fn shown(st: &mut AuthorityState) -> u64 {
    let (_, extra) = st
        .dim
        .factory
        .as_mut()
        .unwrap()
        .vault_external(TERM, &mut st.dim.chests.containers);
    let host = st.factory.as_mut().unwrap();
    let view = host.vault_view_with(TERM, None, &extra).unwrap();
    let line = view.lines.iter().find(|l| l.key == "plank");
    line.map_or(0, |l| l.count)
}

#[test]
fn taking_over_the_wire_drains_the_disk_then_the_box_beside_the_port() {
    let (_dir, mut st) = server();
    let plank = st.chests.containers.items().id("plank").unwrap();
    let mut slots = vec![None; 27];
    slots[0] = Some(ItemStack::new(plank, 10));
    st.chests.containers.set_slots(BOX, slots);
    assert_eq!(shown(&mut st), 18);
    let take = |qty| VaultOp::Take {
        item: "plank".into(),
        qty,
    };
    assert!(send(&mut st, 1, take(19)).is_err(), "合起来只有 18");
    assert_eq!((shown(&mut st), boxed(&st)), (18, 10));
    assert_eq!(send(&mut st, 2, take(12)).unwrap().revision, 1);
    assert_eq!((shown(&mut st), boxed(&st), bag(&st, "plank")), (6, 6, 12));
    // 全从箱子里拿时库网没有改动，修订不动。
    assert_eq!(send(&mut st, 3, take(2)).unwrap().revision, 1);
    assert_eq!((shown(&mut st), boxed(&st), bag(&st, "plank")), (4, 4, 14));
}

#[test]
fn the_pocket_terminal_reaches_a_wireless_point_from_further_away() {
    use crate::authority::vault_reach::reaches;
    const POINT: [Coord; 3] = [2, 1, 0];
    let (_dir, mut st) = server();
    // 接入点单独放，别让它进公用场景（它本身算一个终端）。
    let at = ChunkPos::new(0, 0, 0);
    st.grants.grant(hash_ticket(&[7; 32]), ME, 1, at).unwrap();
    st.wildlife.load(at);
    let block = st
        .catalog
        .block_table
        .id("base:vault_wireless_point")
        .unwrap();
    st.land_bulk(&group(&[(POINT, block)])).unwrap();
    st.sync_factory().unwrap();
    let far = PlayerId(8);
    st.players.admit(far, None, [3.5, 1.0, 14.5], 0);
    assert!(!reaches(&st, far, POINT), "没拿随身终端");
    let stage = st.players.plan_give(far, "vault_tool_pocket", 1).unwrap();
    st.players.commit_stage(stage, 0);
    assert!(reaches(&st, far, POINT));
    assert!(!reaches(&st, far, TERM), "只认接入点");
    // 16 格外就用不到了。
    let out = PlayerId(9);
    st.players.admit(out, None, [3.5, 1.0, 20.5], 0);
    let stage = st.players.plan_give(out, "vault_tool_pocket", 1).unwrap();
    st.players.commit_stage(stage, 0);
    assert!(!reaches(&st, out, POINT));
    use crate::authority::vault_reach::{dock, only_by_pocket};
    assert!(only_by_pocket(&st, far, POINT));
    // 站得远不算到了跟前，不绑定也不充电。
    let host = st.factory.as_mut().unwrap();
    host.vault_spend(far.0);
    dock(&mut st, far, POINT);
    assert!(st.factory.as_ref().unwrap().vault_charged(far.0));
    assert!(st
        .factory
        .as_mut()
        .unwrap()
        .vault_view(POINT, None)
        .is_some());
}

#[test]
fn a_pocket_terminal_has_2000_uses_and_docking_fills_it_again() {
    let (_dir, mut st) = server();
    let host = st.factory.as_mut().unwrap();
    host.vault_dock(ME.0, TERM);
    let mut uses = 0;
    while host.vault_charged(ME.0) && uses <= 2_000 {
        host.vault_spend(ME.0);
        uses += 1;
    }
    assert_eq!(uses, 2_000);
    host.vault_dock(ME.0, TERM);
    assert!(host.vault_charged(ME.0), "到跟前充满");
}

#[test]
fn a_full_omni_opens_the_network_you_docked_at_from_anywhere() {
    use crate::authority::vault_reach::{only_by_pocket, reaches};
    let (_dir, mut st) = server();
    let far = PlayerId(8);
    st.players.admit(far, None, [500.5, 1.0, 500.5], 0);
    let give = |st: &mut AuthorityState| {
        let stage = st.players.plan_give(far, mw_omni::ITEM, 1).unwrap();
        st.players.commit_stage(stage, 0);
    };
    give(&mut st);
    st.tools.omni.insert_for_test(far, mw_omni::CORES[0]);
    st.factory.as_mut().unwrap().vault_dock(far.0, TERM);
    assert!(!reaches(&st, far, TERM), "一件核心只解锁复制");
    st.tools.omni.insert_for_test(far, mw_omni::CORES[1]);
    assert!(reaches(&st, far, TERM));
    assert!(!only_by_pocket(&st, far, TERM), "万象仪不耗终端的电");
    // 没亲自绑定过的人，插满了也打不开。
    let other = PlayerId(9);
    st.players.admit(other, None, [500.5, 1.0, 500.5], 0);
    let stage = st.players.plan_give(other, mw_omni::ITEM, 1).unwrap();
    st.players.commit_stage(stage, 0);
    st.tools.omni.insert_for_test(other, mw_omni::CORES[0]);
    st.tools.omni.insert_for_test(other, mw_omni::CORES[1]);
    assert!(!reaches(&st, other, TERM));
    // 丢下万象仪立即失效。
    let item = st.players.registry().id(mw_omni::ITEM).unwrap();
    let mut core = st.players.state.core(far.0).unwrap().clone();
    core.survival.inv.remove(item, 1);
    st.players.state.insert(far.0, core, 0);
    assert!(!reaches(&st, far, TERM));
}

/// 终端里各行 `copper_hammer` 的资源名和件数。
fn hammers(st: &mut AuthorityState) -> Vec<(String, u64)> {
    let (_, extra) = st
        .dim
        .factory
        .as_mut()
        .unwrap()
        .vault_external(TERM, &mut st.dim.chests.containers);
    let host = st.factory.as_mut().unwrap();
    let view = host.vault_view_with(TERM, None, &extra).unwrap();
    assert_eq!(TerminalView::decode(&view.encode()), Ok(view.clone()));
    let lines = view.lines.into_iter();
    let found = lines.filter(|l| l.key.starts_with("copper_hammer"));
    found.map(|l| (l.key, l.count)).collect()
}

#[test]
fn a_worn_tool_is_listed_apart_and_keeps_its_wear_through_take_and_put() {
    let (_dir, mut st) = server();
    // 箱子和背包各用一份物品表，和开服时一样：附加数据的句柄互不相通。
    let items = Arc::new(st.players.registry().fresh());
    st.chests = crate::authority::chests::ChestHost::new(items.clone());
    let chest = mw_mod_containers::Chest::from_slots(vec![None; 27], items.clone());
    st.chests.containers.insert(BOX, chest);
    let id = items.id("copper_hammer").expect("铜矿锤在物品表里");
    let fresh = ItemStack::new(id, 1);
    let worn = items.with_entry(
        fresh,
        mw_items::TOOL_WEAR_KEY,
        Some(32u32.to_le_bytes().into()),
    );
    let mut slots = vec![None; 27];
    slots[0] = Some(worn);
    slots[1] = Some(fresh);
    st.chests.containers.set_slots(BOX, slots);
    let name = "copper_hammer#tool.wear=20000000";
    let both = |st: &mut AuthorityState| {
        let mut rows = hammers(st);
        rows.sort();
        rows
    };
    let expected = vec![("copper_hammer".to_owned(), 1), (name.to_owned(), 1)];
    assert_eq!(both(&mut st), expected, "新的和用过的分开两行");

    let take = VaultOp::Take {
        item: name.into(),
        qty: 1,
    };
    send(&mut st, 1, take.clone()).unwrap();
    assert_eq!(hammers(&mut st), vec![("copper_hammer".to_owned(), 1)]);
    let held = |st: &AuthorityState| {
        let core = st.players.core(ME).unwrap();
        let inv = &core.inv(mw_mod_player::Mode::Survival).inv;
        let found = inv.slots().iter().enumerate();
        found
            .filter_map(|(i, s)| Some((i, (*s)?)))
            .find(|(_, s)| st.players.registry().get(s.item).key == "copper_hammer")
    };
    let (slot, stack) = held(&st).expect("进了背包");
    let wear = st.players.registry().entry(stack, mw_items::TOOL_WEAR_KEY);
    assert_eq!(wear, Some(32u32.to_le_bytes().to_vec()), "耐久原样带回");
    assert!(send(&mut st, 2, take.clone()).is_err(), "只有这一把");

    // 存回去先进盘，数据不丢。
    let put = VaultOp::Put {
        slot: slot as u16,
        item: name.into(),
        qty: 1,
    };
    send(&mut st, 3, put).unwrap();
    assert!(held(&st).is_none());
    assert_eq!(boxed(&st), 1, "进了盘，不在箱子里");
    assert_eq!(both(&mut st), expected);
    send(&mut st, 4, take).unwrap();
    let (_, stack) = held(&st).unwrap();
    let wear = st.players.registry().entry(stack, mw_items::TOOL_WEAR_KEY);
    assert_eq!(wear, Some(32u32.to_le_bytes().to_vec()));
}
