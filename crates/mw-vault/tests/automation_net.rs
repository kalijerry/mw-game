//! 库网高级自动化测试（网络拓扑）：子网过滤隔离与瞬时拓扑上线重连。

use mw_vault::channels::{DeviceKind, Layout, LineKind, Verdict};
use mw_vault::media::Medium;
use mw_vault::subnet::{ResourceFilter, Subnet, SubnetError, SubnetRouter, TunnelPolicy};
use mw_vault::topology::{LiveTopology, TopologyEvent};

#[test]
fn subnet_filtering_isolation_and_passthrough() {
    let mut router = SubnetRouter::new();
    const IRON_ORE: (Medium, u32) = (Medium::Item, 1);
    const IRON_INGOT: (Medium, u32) = (Medium::Item, 2);
    const SECRET_PART: (Medium, u32) = (Medium::Item, 9);
    const WATER: (Medium, u32) = (Medium::Fluid, 10);

    // 主网 1
    router
        .register(Subnet {
            id: 1,
            parent: None,
            policy: TunnelPolicy::default(),
        })
        .unwrap();

    // 冶炼子网 2：只允许进矿石与水，只允许出铁锭
    router
        .register(Subnet {
            id: 2,
            parent: Some(1),
            policy: TunnelPolicy {
                inbound: ResourceFilter::allow_only([IRON_ORE, WATER]),
                outbound: ResourceFilter::allow_only([IRON_INGOT]),
                passthrough: false,
            },
        })
        .unwrap();

    // 组装子网 3：只允许进铁锭，允许透传
    router
        .register(Subnet {
            id: 3,
            parent: Some(1),
            policy: TunnelPolicy {
                inbound: ResourceFilter::allow_only([IRON_INGOT]),
                outbound: ResourceFilter::deny([SECRET_PART]),
                passthrough: true,
            },
        })
        .unwrap();

    // 拒绝形成环路
    assert_eq!(
        router.register(Subnet {
            id: 1,
            parent: Some(2),
            policy: TunnelPolicy::default(),
        }),
        Err(SubnetError::Cycle)
    );

    assert!(router.can_import(2, IRON_ORE.0, IRON_ORE.1));
    assert!(!router.can_import(2, SECRET_PART.0, SECRET_PART.1));
    assert!(router.can_export(2, IRON_INGOT.0, IRON_INGOT.1));
    assert!(!router.can_export(2, IRON_ORE.0, IRON_ORE.1));

    // 子网 2 -> 主网 1 -> 子网 3：铁锭允许直通交换，矿石与内部件被隔离
    assert!(router.route_allowed(2, 3, IRON_INGOT.0, IRON_INGOT.1));
    assert!(!router.route_allowed(2, 3, IRON_ORE.0, IRON_ORE.1));
    assert!(!router.route_allowed(3, 2, SECRET_PART.0, SECRET_PART.1));

    // reachable_for 确定性升序
    assert_eq!(
        router.reachable_for(2, IRON_INGOT.0, IRON_INGOT.1),
        vec![1, 2, 3]
    );
    assert_eq!(router.reachable_for(2, IRON_ORE.0, IRON_ORE.1), vec![2]);
}

#[test]
fn live_topology_refreshes_instantly_on_node_changes() {
    let mut topo = LiveTopology::new(Layout::default());
    assert_eq!(topo.revision(), 0);

    // 放入控制核、线缆和终端，立即上线
    let diff = topo.apply_batch([
        TopologyEvent::AddCore { at: [0, 0, 0] },
        TopologyEvent::AddLine {
            at: [1, 0, 0],
            kind: LineKind::Light,
        },
        TopologyEvent::AddDevice {
            id: 10,
            kind: DeviceKind::Terminal,
            at: [2, 0, 0],
        },
    ]);
    assert_eq!(diff.revision, 1);
    assert_eq!(diff.came_online, vec![10]);
    assert!(diff.went_offline.is_empty());
    assert!(topo.is_online(10));
    assert_eq!(topo.verdict(10), Some(&Verdict::Online { hops: 2 }));

    // 远程接口先放在孤立位置，随后 BindRemote 立即重连上线
    let offline_diff = topo.apply(TopologyEvent::AddDevice {
        id: 20,
        kind: DeviceKind::Feed,
        at: [50, 0, 0],
    });
    assert!(offline_diff.came_online.is_empty());
    assert!(!topo.is_online(20));

    let bind_diff = topo.apply(TopologyEvent::BindRemote {
        id: 20,
        kind: DeviceKind::Feed,
        at: [0, 1, 0],
    });
    assert_eq!(bind_diff.came_online, vec![20]);
    assert!(topo.is_online(20));
    assert_eq!(topo.verdict(20), Some(&Verdict::Online { hops: 1 }));

    // 扳手断开线缆面向控制核的 -x 面（位 1）：线缆与控制核拆成两张网，终端退回小网仍在线但跳数变为 1
    let split_diff = topo.apply(TopologyEvent::SetCut {
        at: [1, 0, 0],
        mask: 1 << 1,
    });
    assert_eq!(split_diff.net_count_after, 2);
    assert_eq!(split_diff.reconnected, vec![(10, 1)]);
    assert!(topo.is_online(10));

    // 扳手再断开线缆面向终端的 +x 面（位 0）：终端立刻离线
    let cut_diff = topo.apply(TopologyEvent::SetCut {
        at: [1, 0, 0],
        mask: (1 << 1) | (1 << 0),
    });
    assert_eq!(cut_diff.went_offline, vec![10]);
    assert!(!topo.is_online(10));
}
