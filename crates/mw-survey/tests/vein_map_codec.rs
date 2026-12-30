//! 矿脉发现记录、叠加筛选条件与一键标点指令编解码及校验测试。

use mw_coord::Coord;
use mw_survey::{
    decode_overlay_filter, encode_overlay_filter, validate_overlay_filter, OverlayFilter,
    OverlayLayer, SiteKey, SiteKind, VeinDiscoveryRecord, VeinPinAction, VeinStatus,
    VeinWaypointBook, MAX_FILTER_SPECIES, MAX_PIN_LABEL_LEN, MAX_QUERY_LEN, MAX_SECONDARY_COUNT,
    MAX_SPECIES_NAME_LEN, MAX_VEIN_RADIUS,
};
use std::collections::BTreeSet;

fn sample_record() -> VeinDiscoveryRecord {
    let x: Coord = 1_500_000_000_000;
    let z: Coord = -2_500_000_000_000;
    VeinDiscoveryRecord {
        site: SiteKey {
            kind: SiteKind::Deposit,
            pos: [x, 24, z],
        },
        primary: "tin".into(),
        secondary: vec!["copper".into(), "sulfur".into()],
        radius: 18,
        status: VeinStatus::Pending,
        remaining: Some(240),
        discovered_ms: 42_000,
        source_player: 7,
    }
}

#[test]
fn discovery_record_roundtrip_and_node_conversion() {
    let rec = sample_record();
    let encoded = rec.encode().expect("合法发现记录应编码成功");
    let decoded = VeinDiscoveryRecord::decode(&encoded).expect("合法发现记录应解码成功");
    assert_eq!(decoded, rec);

    let node = decoded.into_overlay_node();
    assert_eq!(node.primary, "tin");
    assert_eq!(node.secondary, vec!["copper", "sulfur"]);
    assert_eq!(node.radius, 18);
    assert_eq!(node.pos[0], 1_500_000_000_000);
    assert_eq!(node.pos[2], -2_500_000_000_000);
}

#[test]
fn discovery_record_validation_rejects_bad_inputs() {
    let mut rec = sample_record();
    rec.primary = "   ".into();
    assert!(rec.validate().is_err());
    assert!(rec.encode().is_err());

    let mut rec = sample_record();
    rec.primary = "a".repeat(MAX_SPECIES_NAME_LEN + 1);
    assert!(rec.validate().is_err());

    let mut rec = sample_record();
    rec.secondary = vec!["tin".into()];
    assert!(rec.validate().is_err());

    let mut rec = sample_record();
    rec.secondary = vec!["copper".into(), "copper".into()];
    assert!(rec.validate().is_err());

    let mut rec = sample_record();
    rec.secondary = (0..=MAX_SECONDARY_COUNT)
        .map(|i| format!("ore_{i}"))
        .collect();
    assert!(rec.validate().is_err());

    let mut rec = sample_record();
    rec.radius = MAX_VEIN_RADIUS + 1;
    assert!(rec.validate().is_err());

    let mut rec = sample_record();
    rec.site.kind = SiteKind::FluidField;
    rec.remaining = Some(1001);
    assert!(rec.validate().is_err());

    let mut bytes = sample_record().encode().unwrap();
    bytes.push(0xAA);
    assert!(VeinDiscoveryRecord::decode(&bytes).is_err());

    let mut bad_magic = sample_record().encode().unwrap();
    bad_magic[0] ^= 0xFF;
    assert!(VeinDiscoveryRecord::decode(&bad_magic).is_err());

    let mut bad_ver = sample_record().encode().unwrap();
    bad_ver[4] = 99;
    assert!(VeinDiscoveryRecord::decode(&bad_ver).is_err());
}

#[test]
fn overlay_filter_roundtrip_and_strict_decode() {
    let filter = OverlayFilter {
        species: Some(BTreeSet::from(["copper".into(), "tin".into()])),
        query: Some("oil".into()),
        statuses: Some(BTreeSet::from([VeinStatus::Pending, VeinStatus::Active])),
        kinds: Some(BTreeSet::from([SiteKind::Deposit, SiteKind::FluidField])),
    };
    let encoded = encode_overlay_filter(&filter).expect("合法筛选条件应编码成功");
    let decoded = decode_overlay_filter(&encoded).expect("合法筛选条件应解码成功");
    assert_eq!(decoded, filter);

    let empty = OverlayFilter::default();
    let enc_empty = encode_overlay_filter(&empty).unwrap();
    assert_eq!(decode_overlay_filter(&enc_empty).unwrap(), empty);

    let mut trailing = encoded.clone();
    trailing.push(0);
    assert!(decode_overlay_filter(&trailing).is_err());

    let mut bad_flags = encoded.clone();
    bad_flags[5] |= 0b1000_0000;
    assert!(decode_overlay_filter(&bad_flags).is_err());

    let too_many = OverlayFilter {
        species: Some(
            (0..=MAX_FILTER_SPECIES)
                .map(|i| format!("sp_{i}"))
                .collect(),
        ),
        ..Default::default()
    };
    assert!(validate_overlay_filter(&too_many).is_err());

    let bad_query = OverlayFilter {
        query: Some("q".repeat(MAX_QUERY_LEN + 1)),
        ..Default::default()
    };
    assert!(validate_overlay_filter(&bad_query).is_err());
}

#[test]
fn pin_action_roundtrip_validation_and_apply() {
    let rec = sample_record();
    let site = rec.site;
    let mut overlay = OverlayLayer::default();
    overlay.upsert(rec.into_overlay_node());

    let pin = VeinPinAction::Pin {
        site,
        label: Some("主锡矿".into()),
        at_ms: 50_000,
    };
    let encoded = pin.encode().expect("标点指令应编码成功");
    let decoded = VeinPinAction::decode(&encoded).expect("标点指令应解码成功");
    assert_eq!(decoded, pin);

    let mut book = VeinWaypointBook::default();
    assert!(decoded.apply_to_book(&mut book, &overlay).unwrap());
    assert_eq!(book.active_len(), 1);
    assert_eq!(book.get(&site).unwrap().label, "主锡矿");

    let unpin = VeinPinAction::Unpin {
        site,
        at_ms: 60_000,
    };
    let enc_unpin = unpin.encode().unwrap();
    let dec_unpin = VeinPinAction::decode(&enc_unpin).unwrap();
    assert_eq!(dec_unpin, unpin);
    assert!(dec_unpin.apply_to_book(&mut book, &overlay).unwrap());
    assert_eq!(book.active_len(), 0);

    let bad_label = VeinPinAction::Pin {
        site,
        label: Some("x".repeat(MAX_PIN_LABEL_LEN + 1)),
        at_ms: 70_000,
    };
    assert!(bad_label.validate().is_err());
    assert!(bad_label.encode().is_err());

    let missing_site = SiteKey {
        kind: SiteKind::Ruin,
        pos: [999, 0, -999],
    };
    let missing_pin = VeinPinAction::Pin {
        site: missing_site,
        label: None,
        at_ms: 80_000,
    };
    assert!(missing_pin.apply_to_book(&mut book, &overlay).is_err());
}
