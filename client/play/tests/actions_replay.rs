//! 玩家载荷往返：背包格位原样，编码逐字节相同。
use mw_items::PlayerInv;
use mw_play::PlayerHost;
use std::sync::Arc;

#[test]
fn the_host_player_payload_round_trips_after_moving_a_stack() {
    let (items, _) = mw_play::default_items().unwrap();
    let items = Arc::new(items);
    let mut creative = PlayerInv::new();
    creative.sync(&items);
    let mut host = PlayerHost::new(Arc::clone(&items), creative);
    host.survival()
        .give_all([mw_items::ItemStack::new(items.id("dirt").unwrap(), 9)]);
    // 把第 0 格的 9 块泥土挪到第 5 格。
    let inv = &mut host.survival().inv.inv;
    let stack = inv.get(0);
    inv.set(0, None);
    inv.set(5, stack);
    // 载荷往返后与原文逐字节相同。
    let dirt = items.id("dirt").unwrap();
    assert_eq!(host.inv().inv.get(0), None);
    assert_eq!(
        host.inv().inv.get(5).map(|s| (s.item, s.count)),
        Some((dirt, 9))
    );
    let text = host.encode();
    let mut other = PlayerHost::new(Arc::clone(&items), PlayerInv::new());
    other.decode(&text).unwrap();
    assert_eq!(other.encode(), text);
    assert_eq!(other.inv().inv.get(5), host.inv().inv.get(5));
}
