//! 站点层集成单测：兼容旧版 v1 存档、贡献记名与防吞超额、配电切换与断电停泵、
//! 滤材补货去重与 599L/600L/到货存读档、通关仅触发一次且读档保留。

use crate::{Depot, PowerPriority, Pump, PumpState};
use mw_expedition::map::{passage, LAMP_OFF, LAMP_ON};
use mw_expedition::report::StopReason;
use mw_expedition::rules::{DRAINAGE, DRY_ML, FREIGHT_LIFT, LIGHTING};
use mw_expedition::service::{SERVICE_WINDOW_MS, STABLE_SERVICE_CYCLES, WATER_PER_FILTER_ML};
use mw_runtime::sites::world_link::{Outbox, WorldRequest, WorldRequests};
use mw_runtime::sites::Site;

fn decode_receipt(bytes: &[u8]) -> (u32, u32, bool, bool, u64) {
    assert_eq!(bytes.len(), 18);
    let accepted = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let returned = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let completed_now = bytes[8] != 0;
    let duplicate = bytes[9] != 0;
    let rev = u64::from_le_bytes(bytes[10..18].try_into().unwrap());
    (accepted, returned, completed_now, duplicate, rev)
}

fn reply_pump_power(p: &mut Pump, powered: bool, passage_air: bool) {
    let reqs = p.view().world_requests();
    let Some(WorldRequest::Read { id, offsets }) = reqs.first() else {
        panic!("应有一条读世界请求");
    };
    let mut args = vec![id.to_string()];
    args.push(if powered { LAMP_ON } else { LAMP_OFF }.to_owned());
    let cells = passage();
    for i in 1..offsets.len() {
        if passage_air {
            args.push("base:air".to_owned());
        } else {
            args.push(cells[i - 1].1.to_owned());
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    p.edit("world", &refs).unwrap();
}

/// 旧版 v1 二进制存档（无 EXT_TAG 尾部）仍可无损读档。
#[test]
fn legacy_v1_saves_decode_cleanly() {
    let mut depot_v1 = vec![0u8]; // lit = false
    for d in [1u32, 2, 0] {
        depot_v1.extend(d.to_le_bytes());
    }
    Outbox::default().encode_into(&mut depot_v1);
    let depot = Depot::decode(&depot_v1).unwrap();
    let dv = depot.view();
    assert!(!dv.lit);
    assert_eq!(
        dv.rows,
        vec![("gear", 1, 3), ("cable", 2, 4), ("circuit", 0, 1)]
    );

    let mut pump_v1 = vec![1u8, 0u8]; // powered = true, open = false
    pump_v1.extend(900_000u64.to_le_bytes());
    for d in [4u32, 2, 4] {
        pump_v1.extend(d.to_le_bytes());
    }
    Outbox::default().encode_into(&mut pump_v1);
    let pump = Pump::decode(&pump_v1).unwrap();
    let pv = pump.view();
    assert_eq!(pv.water_l, 900);
    assert_eq!(pv.state, PumpState::Pumping);
    assert!(!pv.victory_achieved);

    // 非法尾部字节仍然报错拒绝。
    let mut bad = depot_v1;
    bad.push(0xFF);
    assert!(Depot::decode(&bad).is_err());
}

/// 登记台并发交最后一件：贡献记名、不吞超额物资、只竣工一次、读档保留。
#[test]
fn depot_offer_tracks_contributors_and_completes_once() {
    let mut d = Depot::place(&[]).unwrap();
    d.edit_by(Some(10), "store", &["gear", "2"]).unwrap();
    d.edit_by(Some(11), "store", &["cable", "4"]).unwrap();
    d.edit_by(Some(10), "store", &["circuit", "1"]).unwrap();

    let r1 = decode_receipt(&d.edit_by(Some(20), "offer", &["gear", "3", "9"]).unwrap());
    assert_eq!((r1.0, r1.1, r1.2, r1.3), (1, 2, true, false));

    let r2 = decode_receipt(&d.edit_by(Some(21), "offer", &["gear", "2", "1"]).unwrap());
    assert_eq!((r2.0, r2.1, r2.2, r2.3), (0, 2, false, false));

    let dup = decode_receipt(&d.edit_by(Some(20), "offer", &["gear", "1", "9"]).unwrap());
    assert_eq!((dup.0, dup.1, dup.2, dup.3), (0, 0, false, true));

    let restored = Depot::decode(&d.encode()).unwrap();
    let v = restored.view();
    assert!(v.completed_once);
    assert_eq!(v.contributions.get(&10), Some(&3));
    assert_eq!(v.contributions.get(&11), Some(&4));
    assert_eq!(v.contributions.get(&20), Some(&1));
    assert_eq!(v.contributions.get(&21), None);
    assert_eq!(LIGHTING.len(), 3);
}

/// 泵站：30 秒断电 / 50 秒恢复 / 110 秒开通 + 优先级切换 + 返回报告。
#[test]
fn pump_site_blackout_priority_and_opening() {
    let mut p = Pump::place(&[]).unwrap();
    for (item, n) in DRAINAGE {
        p.edit_by(Some(1), "store", &[item, &n.to_string()])
            .unwrap();
    }
    p.edit_by(Some(1), "lift", &["on"]).unwrap();

    let mut now = 0u64;
    // 第 1 秒发读电请求，答复供电正常。
    for _ in 0..30 {
        p.advance(now, now + 1_000, 0);
        now += 1_000;
        if !p.view().world_requests().is_empty() {
            reply_pump_power(&mut p, true, false);
        }
    }
    // 首秒在读回供电前未抽水，补 1 秒核对连续 30 秒供电。
    p.advance(now, now + 1_000, 0);
    now += 1_000;
    reply_pump_power(&mut p, true, false);
    assert_eq!(p.view().water_l, 900);
    assert_eq!(p.view().pump_energy, 600);
    assert_eq!(p.view().allocation.lift_shortfall, 10);

    // 切换为货梯优先，排水泵应暂停且水位不变。
    p.edit_by(Some(2), "priority", &["lift"]).unwrap();
    assert_eq!(p.view().priority, PowerPriority::LiftFirst);
    assert_eq!(p.view().stop_reason, StopReason::PowerShortage);
    p.advance(now, now + 5_000, 0);
    now += 5_000;
    reply_pump_power(&mut p, true, false);
    assert_eq!(p.view().water_l, 900);

    // 先读到断电信号再切回排水泵优先，并模拟 20 秒断电停泵。
    p.advance(now, now + 1_000, 0);
    now += 1_000;
    reply_pump_power(&mut p, false, false);
    p.edit_by(Some(2), "priority", &["pump"]).unwrap();
    for _ in 0..20 {
        p.advance(now, now + 1_000, 0);
        now += 1_000;
        reply_pump_power_if_any(&mut p, false);
    }
    assert_eq!(p.view().water_l, 900);
    assert_eq!(p.view().stop_reason, StopReason::NoPower);

    // 恢复供电，抽满 60 秒降到 300L 开通线。
    p.advance(now, now + 1_000, 0);
    now += 1_000;
    reply_pump_power(&mut p, true, false);
    for _ in 0..60 {
        p.advance(now, now + 1_000, 0);
        now += 1_000;
        reply_pump_power_if_any(&mut p, true);
    }
    assert_eq!(p.view().water_l, (DRY_ML / 1000));
    assert_eq!(p.view().pump_energy, 1_800);
    assert_eq!(p.view().state, PumpState::Opening);

    // 先完成水闸写请求确认，再读取全为 air 的检修道 -> Open。
    let write_ids: Vec<u32> = p
        .view()
        .world_requests()
        .into_iter()
        .filter_map(|r| match r {
            WorldRequest::Write { id, .. } => Some(id),
            WorldRequest::Read { .. } => None,
        })
        .collect();
    for id in write_ids {
        p.edit("done", &[&id.to_string(), "1"]).unwrap();
    }
    p.advance(now, now + 1_000, 0);
    reply_pump_power(&mut p, true, true);
    assert_eq!(p.view().state, PumpState::Open);

    // 返回报告严格只读且记录了优先级变更与停工事件。
    let before = p.clone();
    let summary = p.view().report.summary(0, now, 10, 0, 0);
    assert!(!summary.events.is_empty());
    assert_eq!(p, before);
}

fn reply_pump_power_if_any(p: &mut Pump, powered: bool) {
    if !p.view().world_requests().is_empty() {
        reply_pump_power(p, powered, false);
    }
}

/// 泵站：滤材 599L/600L/到货存读档、订单去重、整城通关仅触发一次且读档保留。
#[test]
fn pump_filter_boundaries_dedup_and_single_victory_persist() {
    let mut p = Pump::place(&[]).unwrap();
    for (item, n) in DRAINAGE {
        p.edit_by(Some(1), "store", &[item, &n.to_string()])
            .unwrap();
    }
    p.advance(0, 1_000, 0);
    reply_pump_power(&mut p, true, false);
    p.advance(1_000, 91_000, 0);
    reply_pump_power(&mut p, true, true);
    assert_eq!(p.view().state, PumpState::Open);
    assert!(p.view().lighting_confirmed);

    // 1 份滤材：599L -> 存读档 -> +1L 达 600L 停供 -> 存读档 -> 到货恢复。
    p.edit("filter_add", &["1"]).unwrap();
    let done = u64::from_le_bytes(
        p.edit("filter_process", &["599000"])
            .unwrap()
            .try_into()
            .unwrap(),
    );
    assert_eq!(done, 599_000);
    assert_eq!(p.view().filter_remaining_ml, 1_000);

    let mut p = Pump::decode(&p.encode()).unwrap();
    let done2 = u64::from_le_bytes(
        p.edit("filter_process", &["1000"])
            .unwrap()
            .try_into()
            .unwrap(),
    );
    assert_eq!(done2, 1_000);
    assert_eq!(p.view().service_processed_ml, WATER_PER_FILTER_ML);
    assert!(p.view().out_of_filter);

    let mut p = Pump::decode(&p.encode()).unwrap();
    // 发起补货单，重复刷新与双终端同时打开返回空。
    let opened = p.edit("filter_request", &["1"]).unwrap();
    assert_eq!(opened.len(), 12);
    let order_id = u64::from_le_bytes(opened[0..8].try_into().unwrap());
    let qty = u32::from_le_bytes(opened[8..12].try_into().unwrap());
    assert_eq!(qty, 6);
    assert!(p.edit("filter_request", &["1"]).unwrap().is_empty());
    assert!(p.edit("filter_request", &["2"]).unwrap().is_empty());

    p.edit("filter_accept", &[&order_id.to_string()]).unwrap();
    p.edit("filter_ship", &[&order_id.to_string()]).unwrap();
    assert_eq!(
        p.edit("filter_arrive", &[&order_id.to_string(), "77"])
            .unwrap(),
        vec![1]
    );
    // 迟到回执不再入仓。
    assert_eq!(
        p.edit("filter_arrive", &[&order_id.to_string(), "77"])
            .unwrap(),
        vec![0]
    );
    assert_eq!(p.view().stock_summary.on_hand, 6);
    assert!(!p.view().out_of_filter);

    // 交齐货梯工程单。
    for (item, n) in FREIGHT_LIFT {
        p.edit_by(Some(3), "lift_store", &[item, &n.to_string()])
            .unwrap();
    }
    assert!(p.view().lift_done);
    assert!(!p.view().victory_achieved);

    // 达成 3 个连续 60 秒稳定周期 -> 通关触发。
    p.edit("filter_window", &["0", "10000"]).unwrap();
    for i in 1..=STABLE_SERVICE_CYCLES {
        p.edit("filter_process", &["10000"]).unwrap();
        let t = u64::from(i) * SERVICE_WINDOW_MS;
        assert_eq!(
            p.edit("filter_window", &[&t.to_string(), "10000"]).unwrap(),
            vec![1]
        );
    }
    assert!(p.view().victory_achieved);
    let at = p.view().victory_at_ms;
    assert!(at.is_some());

    // 读档后保持通关，后续窗口不再新增 VictoryReached 事件。
    let mut restored = Pump::decode(&p.encode()).unwrap();
    assert!(restored.view().victory_achieved);
    assert_eq!(restored.view().victory_at_ms, at);
    let count_before = restored.view().report.events().len();
    restored.edit("filter_process", &["10000"]).unwrap();
    let t4 = u64::from(STABLE_SERVICE_CYCLES + 1) * SERVICE_WINDOW_MS;
    restored
        .edit("filter_window", &[&t4.to_string(), "10000"])
        .unwrap();
    assert_eq!(restored.view().victory_at_ms, at);
    let victory_events = restored
        .view()
        .report
        .events()
        .iter()
        .filter(|e| e.kind == mw_expedition::report::BatchEventKind::VictoryReached)
        .count();
    assert_eq!(victory_events, 1);
    assert_eq!(restored.view().report.events().len(), count_before);
}
