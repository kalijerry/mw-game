//! 存档编解码回归单测：已竣工旧版 v1 存档重存再读档、畸形超大长度（`u32::MAX`）拒绝防 OOM。

use crate::{codec, codec_ext, Depot, Pump, PumpState};
use mw_expedition::rules::DRAINAGE;
use mw_expedition::service::{FilterService, MAX_SETTLED_ORDERS};
use mw_runtime::sites::world_link::Outbox;
use mw_runtime::sites::Site;
use std::collections::BTreeSet;

/// 旧版 v1 已竣工存档升级后重存再读档必须成功且保持竣工状态。
#[test]
fn completed_legacy_v1_saves_roundtrip_after_reencode() {
    let mut depot_v1 = vec![1u8]; // lit = true
    for d in [3u32, 4, 1] {
        depot_v1.extend(d.to_le_bytes());
    }
    Outbox::default().encode_into(&mut depot_v1);
    let depot = Depot::decode(&depot_v1).unwrap();
    let re_depot = Depot::decode(&depot.encode()).unwrap();
    assert!(re_depot.view().completed_once);
    assert!(re_depot.view().lit);

    let mut pump_v1 = vec![1u8, 0u8]; // powered = true, open = false
    pump_v1.extend(900_000u64.to_le_bytes());
    for d in [4u32, 2, 4] {
        pump_v1.extend(d.to_le_bytes());
    }
    Outbox::default().encode_into(&mut pump_v1);
    let pump = Pump::decode(&pump_v1).unwrap();
    let re_pump = Pump::decode(&pump.encode()).unwrap();
    assert_eq!(re_pump.view().water_l, 900);
    assert_eq!(re_pump.view().state, PumpState::Pumping);
}

/// 所有扩展解码列表遇到 `u32::MAX` 畸形长度均须安全报错，不得 OOM 或 panic。
#[test]
fn malformed_huge_lengths_are_rejected_without_oom() {
    let huge = u32::MAX.to_le_bytes();

    // 1. ReportLog::events = u32::MAX
    let mut bad_report = vec![0u8, 0u8];
    bad_report.extend(huge);
    assert!(codec_ext::report(&mut bad_report.as_slice()).is_err());

    // 2. OrderState::contributions = u32::MAX
    let mut bad_contrib = vec![0u8; 8]; // revision
    bad_contrib.extend([0u8, 0u8]); // completed_once, completed_at_ms = None
    bad_contrib.extend(huge);
    let base = mw_expedition::rules::Ledger::new(&DRAINAGE);
    assert!(codec::order_meta(&mut bad_contrib.as_slice(), base.clone()).is_err());

    // 3. OrderState::seen_requests = u32::MAX
    let mut bad_seen = vec![0u8; 8];
    bad_seen.extend([0u8, 0u8]);
    bad_seen.extend(0u32.to_le_bytes()); // contributions = 0
    bad_seen.extend(huge);
    assert!(codec::order_meta(&mut bad_seen.as_slice(), base).is_err());

    // 4. FilterService::active_orders = u32::MAX
    let mut bad_svc = vec![0u8; 4 * 4 + 8 * 3]; // stock + ml + next_id
    bad_svc.extend(huge);
    assert!(codec_ext::service(&mut bad_svc.as_slice()).is_err());

    // 5. codec::u64_set = u32::MAX
    assert!(codec::u64_set(&mut huge.as_slice(), MAX_SETTLED_ORDERS).is_err());

    // 6. FilterService::restore 拒绝超出上限的已结算集合
    let too_many: BTreeSet<u64> = (0..=MAX_SETTLED_ORDERS as u64).collect();
    assert!(FilterService::restore(
        0,
        0,
        0,
        0,
        0,
        0,
        1,
        Vec::new(),
        too_many,
        BTreeSet::new(),
        false,
        0,
        None,
        false,
        0,
    )
    .is_err());
}
