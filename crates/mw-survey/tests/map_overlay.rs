//! 矿脉/流体脉叠加层、筛选、矩形查询、状态切换、带图标路标与团队合并测试。

use mw_coord::Coord;
use mw_save::Persist;
use mw_survey::{
    icon_for_site, Entry, Layer, OverlayFilter, OverlayLayer, Reading, RectQuery, SiteKey,
    SiteKind, SiteOverlayNode, SurveyOverlaySave, VeinStatus, VeinWaypointBook, OVERLAY_DOMAIN,
};
use std::collections::BTreeSet;

fn deposit(pos: [Coord; 3], primary: &str, secondary: &[&str], radius: u32) -> SiteOverlayNode {
    SiteOverlayNode::new(
        SiteKind::Deposit,
        pos,
        primary,
        secondary.iter().map(|s| (*s).to_owned()).collect(),
        radius,
        VeinStatus::Pending,
        Some(120),
        100,
    )
}

fn fluid(pos: [Coord; 3], name: &str, permille: u32, radius: u32) -> SiteOverlayNode {
    SiteOverlayNode::new(
        SiteKind::FluidField,
        pos,
        name,
        vec![],
        radius,
        VeinStatus::Pending,
        Some(permille),
        100,
    )
}

#[test]
fn coord_rect_query_supports_64bit_and_radius_overlap() {
    let far_x: Coord = 1_000_000_000_000;
    let far_z: Coord = -2_000_000_000_000;
    let mut layer = OverlayLayer::default();
    let inside = deposit([far_x + 10, 32, far_z + 20], "tin", &["copper"], 8);
    let edge_hit = deposit([far_x - 5, 16, far_z + 10], "sulfur", &[], 6);
    let outside = deposit([far_x + 200, 16, far_z + 200], "iron", &[], 4);
    layer.upsert(inside.clone());
    layer.upsert(edge_hit.clone());
    layer.upsert(outside);

    // 对角点反向传入应自动规范化。
    let rect = RectQuery::from_corners([far_x + 50, far_z + 50], [far_x, far_z]);
    let hits = layer.query_rect(rect, &OverlayFilter::default());
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().any(|n| n.primary == "tin"));
    assert!(hits.iter().any(|n| n.primary == "sulfur"));
}

#[test]
fn filter_by_primary_secondary_query_status_and_kind() {
    let mut layer = OverlayLayer::default();
    let tin = deposit([0, 20, 0], "tin", &["copper", "tin", ""], 12);
    assert_eq!(tin.secondary, vec!["copper".to_owned()]);
    let oil = fluid([50, -10, 0], "crude_oil", 1500, 24);
    assert_eq!(oil.remaining, Some(1000));
    let mut depleted = deposit([100, 12, 0], "iron", &["nickel"], 10);
    depleted.status = VeinStatus::Depleted;
    depleted.remaining = Some(0);
    layer.upsert(tin);
    layer.upsert(oil);
    layer.upsert(depleted);

    let f_species = OverlayFilter {
        species: Some(BTreeSet::from(["copper".to_owned()])),
        ..Default::default()
    };
    let hits = layer.filter_nodes(&f_species);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].primary, "tin");

    let f_query = OverlayFilter {
        query: Some("OIL".to_owned()),
        kinds: Some(BTreeSet::from([SiteKind::FluidField])),
        ..Default::default()
    };
    let hits = layer.filter_nodes(&f_query);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].primary, "crude_oil");

    let f_status = OverlayFilter {
        statuses: Some(BTreeSet::from([VeinStatus::Depleted])),
        ..Default::default()
    };
    let hits = layer.filter_nodes(&f_status);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].primary, "iron");
}

#[test]
fn status_transitions_and_sync_from_survey_layer() {
    let mut overlay = OverlayLayer::default();
    let node = deposit([12, 24, -8], "mica", &[], 6);
    let key = node.key();
    overlay.upsert(node);

    // 较旧时间戳不得回滚状态。
    assert!(!overlay.set_status(&key, VeinStatus::Active, 50));
    assert_eq!(overlay.get(&key).unwrap().status, VeinStatus::Pending);

    assert!(overlay.set_status(&key, VeinStatus::Active, 200));
    assert_eq!(overlay.get(&key).unwrap().status, VeinStatus::Active);

    let mut survey = Layer::default();
    survey.record(
        key,
        Entry {
            level: 3,
            reading: Some(Reading {
                remaining: 0,
                at_ms: 500,
            }),
            vein_meta: None,
        },
    );
    overlay.sync_from_layer(&survey);
    let updated = overlay.get(&key).unwrap();
    assert_eq!(updated.status, VeinStatus::Depleted);
    assert_eq!(updated.remaining, Some(0));
    assert_eq!(updated.updated_ms, 500);
}

#[test]
fn waypoint_pin_with_icon_serialization_and_persist_roundtrip() {
    let tin = deposit([32, 18, -64], "Tin", &["copper"], 10);
    let oil = fluid([80, -30, 128], "oil", 800, 20);
    assert_eq!(icon_for_site(SiteKind::Deposit, "Tin"), "ore:tin");
    assert_eq!(icon_for_site(SiteKind::FluidField, "oil"), "fluid:oil");
    assert_eq!(icon_for_site(SiteKind::Ruin, ""), "ruin:unknown");

    let mut save = SurveyOverlaySave::default();
    save.overlay.upsert(tin.clone());
    save.overlay.upsert(oil.clone());
    let wp = save.waypoints.pin_node(&tin, 1_000);
    assert_eq!(wp.icon, "ore:tin");
    assert_eq!(wp.label, "Tin");
    assert!(wp.active);
    let custom = save.waypoints.pin_with_label(&oil, "主油井", 1_050);
    assert_eq!(custom.label, "主油井");
    assert_eq!(save.domain(), OVERLAY_DOMAIN);

    let encoded = save.save_state();
    let mut restored = SurveyOverlaySave::default();
    restored.load_state(&encoded).expect("反序列化应成功");
    assert_eq!(restored, save);
    assert_eq!(restored.waypoints.active_len(), 2);

    // 损坏数据必须被拒绝。
    let mut bad = encoded.clone();
    bad.push(0xFF);
    assert!(restored.load_state(&bad).is_err());
    assert!(OverlayLayer::decode(&[99, 0, 0, 0, 0]).is_err());
    assert!(VeinWaypointBook::decode(&[99, 0, 0, 0, 0]).is_err());
}

#[test]
fn team_merge_deduplicates_is_commutative_and_handles_tombstones() {
    let n1 = deposit([10, 20, 30], "tin", &["copper"], 8);
    let mut n1_newer = n1.clone();
    n1_newer.secondary = vec!["zinc".to_owned()];
    n1_newer.status = VeinStatus::Active;
    n1_newer.remaining = Some(40);
    n1_newer.updated_ms = 300;

    let n2 = fluid([50, 0, 60], "water", 900, 16);

    let mut team_a = SurveyOverlaySave::default();
    team_a.overlay.upsert(n1.clone());
    team_a.waypoints.pin_node(&n1, 100);
    team_a.overlay.upsert(n2.clone());
    team_a.waypoints.pin_node(&n2, 100);

    let mut team_b = SurveyOverlaySave::default();
    team_b.overlay.upsert(n1_newer.clone());
    team_b.waypoints.pin_node(&n1_newer, 100);
    assert!(team_b.waypoints.remove(&n1.key(), 400));

    let mut ab = team_a.clone();
    ab.merge(&team_b);
    let mut ba = team_b.clone();
    ba.merge(&team_a);

    assert_eq!(ab, ba);
    assert_eq!(ab.overlay.len(), 2);
    let merged_n1 = ab.overlay.get(&n1.key()).unwrap();
    assert_eq!(merged_n1.status, VeinStatus::Active);
    assert_eq!(
        merged_n1.secondary,
        vec!["copper".to_owned(), "zinc".to_owned()]
    );
    assert_eq!(ab.waypoints.active_len(), 1);
    assert!(ab.waypoints.get(&n1.key()).is_some_and(|w| !w.active));
    assert!(ab
        .waypoints
        .active_waypoints()
        .iter()
        .all(|w| w.site == n2.key()));

    // 幂等性：再次合并不改变结果。
    let before = ab.clone();
    ab.merge(&team_b);
    assert_eq!(ab, before);

    // 未存在的键删除应返回 false。
    let missing = SiteKey {
        kind: SiteKind::Ruin,
        pos: [999, 0, 999],
    };
    assert!(!ab.waypoints.remove(&missing, 900));
}
