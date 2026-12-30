//! 无线终端命令权限隔离与零数量防误扣电回归测试。

use mw_mod_vault::VaultSystem;
use mw_runtime::System;

#[test]
fn wireless_command_permissions_and_zero_amount_guards() {
    let mut sys = VaultSystem::empty();
    for c in [
        "place 0 0 0 vault_hub_core",
        "place 1 0 0 vault_line_trunk",
        "place 1 1 0 vault_term",
        "place 2 0 0 vault_rack",
        "disk_add 2 0 0 item 1 0",
        "ap_add 1 0 0 0 0 4 1",
        "acl_set 1 3 1",
        "wt_bind 1 9 1 0 0 0 0",
    ] {
        sys.command_as(1, 0, c.as_bytes()).unwrap();
    }
    // 无权限玩家（2）被拒绝升级、充电、查电、查单和覆盖他人绑定。
    for bad in [
        "wt_upgrade 2 9 cross_dim",
        "wt_recharge 2 9",
        "wt_battery 2 9",
        "wt_job 2 0",
        "wt_bind 2 9 1 0 0 0 0",
    ] {
        assert!(sys.command_as(2, 0, bad.as_bytes()).is_err(), "{bad}");
    }
    // 仅 VIEW 玩家（3）可读电量与任务，不可升级/充电/覆盖他人绑定。
    assert!(sys.command_as(3, 0, b"wt_battery 3 9").is_ok());
    assert!(sys.command_as(3, 0, b"wt_job 3 0").is_ok());
    for bad in [
        "wt_upgrade 3 9 cross_dim",
        "wt_recharge 3 9",
        "wt_bind 3 9 1 0 0 0 0",
    ] {
        assert!(sys.command_as(3, 0, bad.as_bytes()).is_err(), "{bad}");
    }
    // 管理员（1）可升级与充电，且 0 数量存取被拒不扣电。
    sys.command_as(1, 0, b"wt_upgrade 1 9 cross_dim").unwrap();
    let before = sys.command_as(1, 0, b"wt_battery 1 9").unwrap();
    assert!(sys
        .command_as(1, 0, b"wt_insert 1 9 1 0 0 0 0 1 1 0 item 10 0")
        .is_err());
    assert!(sys
        .command_as(1, 0, b"wt_extract 1 9 2 0 0 0 0 1 1 0 item 10 0")
        .is_err());
    assert_eq!(sys.command_as(1, 0, b"wt_battery 1 9").unwrap(), before);
    assert!(sys.command_as(1, 0, b"wt_recharge 1 9").is_ok());
}
