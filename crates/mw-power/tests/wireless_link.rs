//! 无线输电策略报价（频道隔离、常驻检查、待机能耗、带宽与损耗守恒）单元测试。

use mw_power::wireless_link::{quote_transfer, WirelessLinkPolicy, WirelessReject};

fn policy(channel: u32, capacity: u64, loss_bps: u32, standby: u64) -> WirelessLinkPolicy {
    WirelessLinkPolicy {
        channel,
        capacity,
        loss_bps,
        standby_power: standby,
        require_loaded: true,
    }
}

#[test]
fn channel_isolation_and_unloaded_anchor_reject_transfer() {
    let p = policy(7, 500, 1_500, 10);
    let wrong_ch = quote_transfer(&p, 8, 1_000, 100, true);
    assert_eq!(wrong_ch.rejected, Some(WirelessReject::ChannelMismatch));
    assert_eq!(
        (wrong_ch.sent, wrong_ch.delivered, wrong_ch.standby),
        (0, 0, 0)
    );

    let unloaded = quote_transfer(&p, 7, 1_000, 100, false);
    assert_eq!(unloaded.rejected, Some(WirelessReject::Unloaded));
    assert_eq!(unloaded.delivered, 0);
}

#[test]
fn power_conservation_standby_capacity_and_full_loss() {
    let p = policy(3, 120, 2_500, 20);
    let q = quote_transfer(&p, 3, 200, 300, true);
    assert_eq!(q.rejected, None);
    assert_eq!(q.standby, 20);
    assert_eq!(q.sent, 120);
    assert_eq!(q.delivered, 90);
    assert_eq!(q.loss, 30);
    assert_eq!(q.delivered + q.loss, q.sent);

    let short = quote_transfer(&p, 3, 19, 100, true);
    assert_eq!(short.rejected, Some(WirelessReject::NoPower));
    let exact_standby = quote_transfer(&p, 3, 20, 100, true);
    assert_eq!(exact_standby.rejected, Some(WirelessReject::NoPower));

    let zero_bw = quote_transfer(&policy(3, 0, 0, 0), 3, 100, 100, true);
    assert_eq!(zero_bw.rejected, Some(WirelessReject::NoBandwidth));

    let full_loss = quote_transfer(&policy(3, 100, 10_000, 0), 3, 100, 100, true);
    assert_eq!(full_loss.rejected, Some(WirelessReject::FullLoss));
}
