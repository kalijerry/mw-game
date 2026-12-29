//! 跨维度无线中继测试：频道/网络/介质隔离、常驻区块协作、断电与缺带宽保护、跨维下单取回。

use std::collections::BTreeMap;

use mw_coord::Coord;
use mw_vault::wireless::Area;
use mw_vault::wireless_config::{
    cell_chunk, RelayChannel, RelayMedium, RelayRole, RelayTier, WirelessRules,
};
use mw_vault::wireless_relay::{RelayAnchor, RelayError, RelayRegistry};
use mw_world::load_tickets::{LoadTickets, TicketSource};

fn tickets_with(area: Area, at: [Coord; 3]) -> BTreeMap<Area, LoadTickets> {
    let mut t = LoadTickets::default();
    t.add(TicketSource::Internal, 0, cell_chunk(at), 1, 1, None, 0)
        .unwrap();
    BTreeMap::from([(area, t)])
}

#[allow(clippy::too_many_arguments)]
fn anchor(
    id: u32,
    net: u32,
    ch: u32,
    medium: RelayMedium,
    role: RelayRole,
    tier: RelayTier,
    area: Area,
    at: [Coord; 3],
    energy: u64,
    who: &[u64],
) -> RelayAnchor {
    RelayAnchor {
        id,
        channel: RelayChannel { net, id: ch },
        medium,
        role,
        tier,
        area,
        at,
        online: true,
        energy_buffer: energy,
        authorized: who.iter().copied().collect(),
    }
}

#[test]
fn relay_channel_isolation_power_cut_bandwidth_and_order_flow() {
    let rules = WirelessRules::default();
    let mut tickets = tickets_with(0, [0, 64, 0]);
    tickets
        .entry(2)
        .or_default()
        .add(
            TicketSource::Internal,
            0,
            cell_chunk([10_000, 64, -10_000]),
            1,
            1,
            None,
            0,
        )
        .unwrap();
    let mut reg = RelayRegistry::new();
    let far = [10_000, 64, -10_000];
    for a in [
        anchor(
            1,
            1,
            10,
            RelayMedium::Power,
            RelayRole::Transmitter,
            RelayTier::Enhanced,
            0,
            [0, 64, 0],
            100,
            &[1],
        ),
        anchor(
            2,
            1,
            10,
            RelayMedium::Power,
            RelayRole::Receiver,
            RelayTier::Enhanced,
            2,
            far,
            100,
            &[1],
        ),
        anchor(
            3,
            1,
            11,
            RelayMedium::Power,
            RelayRole::Receiver,
            RelayTier::Enhanced,
            2,
            far,
            100,
            &[1],
        ),
        anchor(
            4,
            2,
            10,
            RelayMedium::Power,
            RelayRole::Receiver,
            RelayTier::Enhanced,
            2,
            far,
            100,
            &[1],
        ),
        anchor(
            5,
            1,
            10,
            RelayMedium::Item,
            RelayRole::Receiver,
            RelayTier::Enhanced,
            2,
            far,
            100,
            &[1],
        ),
        anchor(
            6,
            1,
            20,
            RelayMedium::Power,
            RelayRole::Transmitter,
            RelayTier::Standard,
            0,
            [0, 64, 0],
            100,
            &[1],
        ),
        anchor(
            7,
            1,
            20,
            RelayMedium::Power,
            RelayRole::Receiver,
            RelayTier::Standard,
            2,
            far,
            100,
            &[1],
        ),
    ] {
        reg.add_anchor(a).unwrap();
    }

    assert_eq!(
        reg.transfer(1, 3, 1, 100, 0, &tickets, rules),
        Err(RelayError::ChannelMismatch)
    );
    assert_eq!(
        reg.transfer(1, 4, 1, 100, 0, &tickets, rules),
        Err(RelayError::ChannelMismatch)
    );
    assert_eq!(
        reg.transfer(1, 5, 1, 100, 0, &tickets, rules),
        Err(RelayError::ChannelMismatch)
    );
    assert_eq!(
        reg.transfer(1, 1, 1, 100, 0, &tickets, rules),
        Err(RelayError::SameRole)
    );
    assert_eq!(
        reg.transfer(1, 2, 99, 100, 0, &tickets, rules),
        Err(RelayError::Unauthorized)
    );
    assert_eq!(
        reg.transfer(6, 7, 1, 100, 0, &tickets, rules),
        Err(RelayError::CrossDimLocked)
    );

    let only_home = tickets_with(0, [0, 64, 0]);
    assert!(matches!(
        reg.transfer(1, 2, 1, 100, 0, &only_home, rules),
        Err(RelayError::AnchorUnloaded { area: 2, .. })
    ));
    assert_eq!(reg.anchor(1).unwrap().energy_buffer, 100);

    let t1 = reg.transfer(1, 2, 1, 600, 100, &tickets, rules).unwrap();
    assert_eq!(
        (t1.sent, t1.received, t1.loss, t1.loss_bps),
        (600, 510, 90, 1_500)
    );
    assert_eq!(
        (
            reg.anchor(1).unwrap().energy_buffer,
            reg.anchor(2).unwrap().energy_buffer
        ),
        (94, 94)
    );
    let t2 = reg.transfer(1, 2, 1, 600, 500, &tickets, rules).unwrap();
    assert_eq!((t2.sent, t2.received, t2.energy_spent), (400, 340, 0));
    assert_eq!(
        reg.transfer(1, 2, 1, 10, 999, &tickets, rules),
        Err(RelayError::BandwidthExhausted { available: 0 })
    );

    let raw = reg.encode();
    let mut restored = RelayRegistry::decode(&raw).unwrap();
    assert_eq!(restored.encode(), raw);
    assert!(restored
        .transfer(1, 2, 1, 50, 1_000, &tickets, rules)
        .is_ok());

    let mut dry = RelayRegistry::new();
    dry.add_anchor(anchor(
        1,
        1,
        1,
        RelayMedium::Item,
        RelayRole::Transmitter,
        RelayTier::Enhanced,
        0,
        [0, 64, 0],
        5,
        &[1],
    ))
    .unwrap();
    dry.add_anchor(anchor(
        2,
        1,
        1,
        RelayMedium::Item,
        RelayRole::Receiver,
        RelayTier::Enhanced,
        2,
        far,
        100,
        &[1],
    ))
    .unwrap();
    assert!(matches!(
        dry.transfer(1, 2, 1, 10, 0, &tickets, rules),
        Err(RelayError::NoPower { .. })
    ));
    assert_eq!(dry.anchor(1).unwrap().energy_buffer, 5);
}
