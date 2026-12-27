//! 联机的盘设置：换优先级、只收现在装着的种类，设置记在盘上。

use super::*;
use crate::authority::terrain::bulk::group;

#[test]
fn priority_and_partition_change_over_the_wire_and_stay_on_the_disk() {
    const RACK: [Coord; 3] = [2, 1, 0];
    let (_dir, mut st) = server();
    let block = st.block_table.id("base:vault_rack").unwrap();
    st.land_bulk(&group(&[(RACK, block)])).unwrap();
    st.sync_factory().unwrap();
    let plank = st.players.registry().id("plank").unwrap().0;
    let stick = st.players.registry().id("stick").unwrap().0;
    let rack = BlockPos::new(RACK[0], RACK[1], RACK[2]);
    let host = st.factory.as_mut().unwrap();
    let priority = VaultOp::Gear(GearOp::DiskPriority { bay: 0 });
    let partition = VaultOp::Gear(GearOp::DiskPartition { bay: 0 });
    assert!(!host.vault_apply(RACK, &priority), "空盘位没有可改的");

    let net = &mut host.vault.as_mut().unwrap().net;
    let items = st.players.registry();
    let blank = mw_items::ItemStack::new(items.id("vault_disk_1").unwrap(), 1);
    let mut disk = mw_vault_host::stack_disk(items, blank).unwrap();
    let host = st.factory.as_mut().unwrap();
    let net = &mut host.vault.as_mut().unwrap().net;
    assert!(net.racks().insert(rack, 0, disk.clone()).is_ok());
    assert!(!host.vault_apply(RACK, &partition), "空盘没有可指定的种类");

    disk.insert(plank, 5);
    let net = &mut host.vault.as_mut().unwrap().net;
    net.racks().eject(rack, 0).unwrap();
    assert!(net.racks().insert(rack, 0, disk).is_ok());
    assert!(host.vault_apply(RACK, &priority));
    assert!(host.vault_apply(RACK, &partition));

    let view = host.vault_view(RACK, None).unwrap();
    let back = TerminalView::decode(&view.encode()).unwrap();
    assert_eq!(back, view, "字节往返不丢");
    let Some(RemotePage::Drive(bays)) = back.page else {
        panic!("盘架要给盘架页");
    };
    let shown = bays[0].as_ref().unwrap();
    assert_eq!((shown.priority, shown.partition), (1, Some(1)));

    let net = &mut host.vault.as_mut().unwrap().net;
    let mut disk = net.racks().eject(rack, 0).unwrap();
    assert_eq!(disk.insert(stick, 1).taken, 0, "指定以后不收别的");
    assert_eq!(disk.priority, 1, "取下来设置还在");
}
