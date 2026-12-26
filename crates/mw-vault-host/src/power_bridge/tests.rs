use super::*;
use std::collections::BTreeSet;

fn ap(net: NetId, area: Area, at: Cell, boosters: u8, online: bool) -> AccessPoint {
    AccessPoint {
        net,
        area,
        at,
        boosters,
        online,
    }
}

#[allow(clippy::too_many_arguments)]
fn relay(
    net: NetId,
    from_area: Area,
    to_area: Area,
    from_at: Cell,
    to_at: Cell,
    boosters: u8,
    loss_bps: u32,
    actors: &[u64],
    online: bool,
) -> CrossDimRelay {
    CrossDimRelay {
        net,
        from_area,
        to_area,
        from_at,
        to_at,
        boosters,
        loss_bps,
        authorized: actors.iter().copied().collect(),
        online,
    }
}

#[test]
fn same_dim_48_tile_boundary_and_area_isolation() {
    let pts = [ap(1, 0, [0, 64, 0], 9, true)];
    assert!(check_wireless_access(&pts, 1, 0, [48, 64, 0]));
    assert!(!check_wireless_access(&pts, 1, 0, [49, 64, 0]));
    assert!(!check_wireless_access(&pts, 1, 1, [0, 64, 0]));
    let offline = [ap(1, 0, [0, 64, 0], 4, false)];
    assert!(!check_wireless_access(&offline, 1, 0, [0, 64, 0]));
}

#[test]
fn cross_dim_relay_requires_pair_authorization_and_source_coverage() {
    let pts = [ap(7, 0, [0, 64, 0], 1, true)];
    let fwd = relay(7, 0, 2, [10, 64, 0], [100, 64, 0], 0, 2_500, &[42], true);
    let rev = relay(7, 2, 0, [100, 64, 0], [10, 64, 0], 0, 2_500, &[42], true);
    assert_eq!(fwd.effective_power(1_000), 750);
    assert_eq!(fwd.relay_cost(100), 125);

    // 同维直连返回 0 损耗。
    assert_eq!(
        check_wireless_access_with_relay(&pts, &[fwd.clone(), rev.clone()], 7, 0, [5, 64, 0], 42),
        Some(RelayCoverage {
            via_relay: false,
            loss_bps: 0
        })
    );
    // 合法双向授权中继命中并返回损耗万分比。
    assert_eq!(
        check_wireless_access_with_relay(&pts, &[fwd.clone(), rev.clone()], 7, 2, [116, 64, 0], 42),
        Some(RelayCoverage {
            via_relay: true,
            loss_bps: 2_500
        })
    );
    // 超出目标端半径失败。
    assert_eq!(
        check_wireless_access_with_relay(&pts, &[fwd.clone(), rev.clone()], 7, 2, [117, 64, 0], 42),
        None
    );
    // 未授权操作者失败。
    assert_eq!(
        check_wireless_access_with_relay(&pts, &[fwd.clone(), rev.clone()], 7, 2, [100, 64, 0], 99),
        None
    );
    // 缺少反向中继失败。
    assert_eq!(
        check_wireless_access_with_relay(&pts, std::slice::from_ref(&fwd), 7, 2, [100, 64, 0], 42),
        None
    );
    // 反向中继未授权该操作者也失败。
    let mut rev_unauth = rev.clone();
    rev_unauth.authorized = BTreeSet::from([7]);
    assert_eq!(
        check_wireless_access_with_relay(&pts, &[fwd.clone(), rev_unauth], 7, 2, [100, 64, 0], 42),
        None
    );
    // 满损 (100%) 中继不可用。
    let full_loss_f = relay(
        7,
        0,
        2,
        [10, 64, 0],
        [100, 64, 0],
        0,
        BPS_SCALE,
        &[42],
        true,
    );
    let full_loss_r = relay(
        7,
        2,
        0,
        [100, 64, 0],
        [10, 64, 0],
        0,
        BPS_SCALE,
        &[42],
        true,
    );
    assert_eq!(
        check_wireless_access_with_relay(&pts, &[full_loss_f, full_loss_r], 7, 2, [100, 64, 0], 42),
        None
    );
    // 源侧接入点离线时中继失效。
    let off_pts = [ap(7, 0, [0, 64, 0], 1, false)];
    assert_eq!(
        check_wireless_access_with_relay(&off_pts, &[fwd, rev], 7, 2, [100, 64, 0], 42),
        None
    );
}

#[test]
fn cross_dim_relay_picks_lowest_loss_deterministically() {
    let pts = [ap(1, 0, [0, 64, 0], 0, true)];
    let high_f = relay(1, 0, 3, [0, 64, 0], [0, 64, 0], 0, 4_000, &[1], true);
    let high_r = relay(1, 3, 0, [0, 64, 0], [0, 64, 0], 0, 4_000, &[1], true);
    let low_f = relay(1, 0, 3, [5, 64, 0], [0, 64, 0], 0, 1_500, &[1], true);
    let low_r = relay(1, 3, 0, [0, 64, 0], [5, 64, 0], 0, 1_500, &[1], true);
    let expected = Some(RelayCoverage {
        via_relay: true,
        loss_bps: 1_500,
    });
    assert_eq!(
        check_wireless_access_with_relay(
            &pts,
            &[high_f.clone(), high_r.clone(), low_f.clone(), low_r.clone()],
            1,
            3,
            [0, 64, 0],
            1
        ),
        expected
    );
    assert_eq!(
        check_wireless_access_with_relay(
            &pts,
            &[low_r, high_r, low_f, high_f],
            1,
            3,
            [0, 64, 0],
            1
        ),
        expected
    );
}

#[test]
fn power_shed_tunnel_split_and_budget_pipeline() {
    let devices = [
        Consumer {
            id: 1,
            disks: 2,
            protected: true,
        }, // load = 3
        Consumer {
            id: 2,
            disks: 1,
            protected: false,
        }, // load = 2
        Consumer {
            id: 3,
            disks: 1,
            protected: false,
        }, // load = 2
    ];
    // cores=1 => core load 2, total load = 2 + 3 + 2 + 2 = 9.
    let plan = evaluate_power_budget(15, &[10, 10], 1, 1, &devices, None);
    assert_eq!(plan.tunnel_allocations, vec![10, 5]);
    assert_eq!(plan.raw_supply, 5);
    assert_eq!(plan.effective_supply, 5);
    assert!(!plan.supply_state.controller_offline);
    // 先停普通设备 3（load 9->7），再停普通设备 2（load 7->5），保电设备 1 保留。
    assert_eq!(plan.supply_state.offline, BTreeSet::from([2, 3]));
    assert_eq!(plan.supply_state.load, 5);

    // 施加 25% 跨维损耗：支路 0 分得 10 -> 有效 7，只停普通设备 3。
    let lossy = evaluate_power_budget(15, &[10, 10], 0, 1, &devices, Some(2_500));
    assert_eq!(lossy.raw_supply, 10);
    assert_eq!(lossy.effective_supply, 7);
    assert_eq!(lossy.supply_state.offline, BTreeSet::from([3]));
    assert_eq!(lossy.supply_state.load, 7);

    // 支路越界供给为 0，控制器离线。
    let out_of_range = evaluate_power_budget(15, &[10, 10], 5, 1, &devices, None);
    assert_eq!(out_of_range.effective_supply, 0);
    assert!(out_of_range.supply_state.controller_offline);
    assert_eq!(out_of_range.supply_state.offline, BTreeSet::from([1, 2, 3]));
}
