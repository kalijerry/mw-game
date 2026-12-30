//! 矿脉/流体脉叠加层与一键标点路标簿跨模块契约测试。

use mw_coord::Coord;
use mw_save::Persist;
use mw_survey::{
    icon_for_site, merge_vein_meta, Entry, Layer, OverlayFilter, OverlayLayer, Reading, RectQuery,
    SiteKey, SiteKind, SiteOverlayNode, SurveyOverlaySave, VeinMeta, VeinPinAction, VeinStatus,
    VeinWaypoint, VeinWaypointBook, MAX_PIN_LABEL_LEN, OVERLAY_DOMAIN,
};
use std::collections::BTreeSet;
use SiteKind::{Deposit as Dep, FluidField as Flu, Ruin};
use VeinStatus::{Active, Depleted, Pending};

fn mk(
    k: SiteKind,
    pos: [Coord; 3],
    p: &str,
    s: &[&str],
    r: u32,
    st: VeinStatus,
) -> SiteOverlayNode {
    SiteOverlayNode::new(
        k,
        pos,
        p,
        s.iter().map(|v| (*v).into()).collect(),
        r,
        st,
        Some(400),
        1_000,
    )
}

fn names<'a>(layer: &'a OverlayLayer, f: &OverlayFilter) -> Vec<&'a str> {
    layer
        .filter_nodes(f)
        .iter()
        .map(|n| n.primary.as_str())
        .collect()
}

#[test]
fn overlay_build_filter_species_and_status_lifecycle() {
    let tin = mk(
        Dep,
        [100, 18, -40],
        "tin",
        &["copper", "tin", ""],
        16,
        Pending,
    );
    let oil = SiteOverlayNode::new(
        Flu,
        [240, -12, 80],
        "crude_oil",
        vec!["brine".into()],
        24,
        Active,
        Some(1_400),
        1_200,
    );
    let iron = mk(Dep, [-60, 22, 120], "iron", &["nickel"], 12, Pending);
    assert_eq!(tin.secondary, vec!["copper".to_owned()]);
    assert_eq!(oil.remaining, Some(1_000));
    assert_eq!(
        (tin.icon_id(), oil.icon_id()),
        ("ore:tin".into(), "fluid:crude_oil".into())
    );
    assert_eq!(icon_for_site(Ruin, "  "), "ruin:unknown");

    let (iron_key, tin_key) = (iron.key(), tin.key());
    let mut overlay = OverlayLayer::default();
    overlay.upsert(tin);
    overlay.upsert(oil);
    overlay.upsert(iron);
    assert_eq!(overlay.len(), 3);

    assert!(!overlay.set_status(&iron_key, Active, 999));
    assert_eq!(overlay.get(&iron_key).unwrap().status, Pending);
    assert!(overlay.set_status(&iron_key, Depleted, 2_000));
    assert_eq!(overlay.get(&iron_key).unwrap().remaining, Some(0));

    let mut survey = Layer::default();
    let reading = Some(Reading {
        remaining: 0,
        at_ms: 2_500,
    });
    survey.record(
        tin_key,
        Entry {
            level: 3,
            reading,
            vein_meta: None,
        },
    );
    overlay.sync_from_layer(&survey);
    assert_eq!(overlay.get(&tin_key).unwrap().status, Depleted);

    let f_sp = OverlayFilter {
        species: Some(BTreeSet::from(["copper".into()])),
        ..Default::default()
    };
    let f_fl = OverlayFilter {
        query: Some("BRINE".into()),
        kinds: Some(BTreeSet::from([Flu])),
        statuses: Some(BTreeSet::from([Active])),
        ..Default::default()
    };
    let f_dep = OverlayFilter {
        statuses: Some(BTreeSet::from([Depleted])),
        ..Default::default()
    };
    assert_eq!(names(&overlay, &f_sp), vec!["tin"]);
    assert_eq!(names(&overlay, &f_fl), vec!["crude_oil"]);
    assert_eq!(names(&overlay, &f_dep), vec!["iron", "tin"]);
    assert_eq!(OverlayLayer::decode(&overlay.encode()).unwrap(), overlay);
}

#[test]
fn overlay_merge_and_vein_meta_commutativity() {
    let pos: [Coord; 3] = [4_000_000_000_000, -32, -5_000_000_000_000];
    let a = mk(Dep, pos, "copper", &["tin"], 10, Pending);
    let b = mk(Dep, pos, "copper", &["quartz"], 22, Active);
    let (mut ab, mut ba) = (OverlayLayer::default(), OverlayLayer::default());
    ab.upsert(a.clone());
    ab.upsert(b.clone());
    ba.upsert(b);
    ba.upsert(a.clone());
    assert_eq!(ab, ba);
    let merged = ab.get(&a.key()).unwrap();
    assert_eq!((merged.status, merged.radius), (Active, 22));
    assert_eq!(
        merged.secondary,
        vec!["quartz".to_owned(), "tin".to_owned()]
    );

    let meta = |a, s, d, g| VeinMeta {
        archetype: Some(a),
        strike_dir: Some(s),
        depth_band: Some(d),
        grade_shell_summary: Some(g),
    };
    let (m1, m2) = (
        meta(2, 1, (-40, 10), [10, 20, 40, 30]),
        meta(5, 4, (-64, -20), [5, 15, 30, 50]),
    );
    let bad = meta(99, 8, (10, -10), [10; 4]);
    assert!(bad.normalized().is_none());
    assert_eq!(
        merge_vein_meta(Some(m1), Some(m2)),
        merge_vein_meta(Some(m2), Some(m1))
    );
    assert_eq!(merge_vein_meta(Some(m1), Some(bad)), m1.normalized());
    assert_eq!(
        merge_vein_meta(Some(m1), Some(m2)).unwrap().depth_band,
        Some((-64, 10))
    );
}

#[test]
fn extreme_64bit_coords_rect_query_and_save_roundtrip() {
    let (hi_x, lo_z): (Coord, Coord) = (Coord::MAX - 200, Coord::MIN + 200);
    let far = mk(Dep, [hi_x, 12, lo_z], "cobalt", &[], 12, Active);
    let edge = mk(Flu, [hi_x - 105, -8, lo_z + 10], "steam", &[], 10, Pending);
    let out_pos = [Coord::MIN + 50, 0, Coord::MAX - 50];
    let out = mk(Ruin, out_pos, "vault", &[], 4, Pending);
    let mut save = SurveyOverlaySave::default();
    save.overlay.upsert(far.clone());
    save.overlay.upsert(edge.clone());
    save.overlay.upsert(out.clone());

    let rect = RectQuery::from_corners([hi_x + 50, lo_z + 50], [hi_x - 100, lo_z - 50]);
    assert!(rect.contains_point(hi_x, lo_z));
    assert!(!rect.contains_point(out.pos[0], out.pos[2]));
    assert!(rect.intersects_circle(edge.pos[0], edge.pos[2], 10));
    assert_eq!(
        save.overlay
            .query_rect(rect, &OverlayFilter::default())
            .len(),
        2
    );

    assert_eq!(save.waypoints.pin_node(&far, 3_500).site.pos, far.pos);
    let action = VeinPinAction::Pin {
        site: edge.key(),
        label: Some("深渊汽泉".into()),
        at_ms: 3_600,
    };
    let dec = VeinPinAction::decode(&action.encode().unwrap()).unwrap();
    assert_eq!(dec, action);
    assert!(dec
        .apply_to_book(&mut save.waypoints, &save.overlay)
        .unwrap());

    assert_eq!(save.domain(), OVERLAY_DOMAIN);
    let mut restored = SurveyOverlaySave::default();
    restored.load_state(&save.save_state()).unwrap();
    assert_eq!(restored, save);
}

#[test]
fn deterministic_waypoint_ordering_and_tombstone_merge() {
    let ruin = mk(Ruin, [10, 0, 10], "", &[], 5, Pending);
    let fluid = mk(Flu, [-500_000_000_000, 4, 200], "", &[], 8, Active);
    let dep = mk(Dep, [-900_000_000_000, 20, -1], "", &[], 6, Pending);
    let (mut a, mut b) = (VeinWaypointBook::default(), VeinWaypointBook::default());
    for n in [&ruin, &fluid, &dep] {
        a.pin_node(n, 200);
    }
    for n in [&dep, &ruin, &fluid] {
        b.pin_node(n, 200);
    }
    let keys = |bk: &VeinWaypointBook| {
        bk.active_waypoints()
            .iter()
            .map(|w| w.site)
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&a), vec![dep.key(), fluid.key(), ruin.key()]);
    assert_eq!(keys(&a), keys(&b));
    assert_eq!(a.get(&dep.key()).unwrap().label, "矿脉");
    assert_eq!(a.get(&fluid.key()).unwrap().label, "流体脉");
    assert_eq!(a.get(&ruin.key()).unwrap().label, "遗迹");

    let mut tomb = a.clone();
    assert!(tomb.remove(&fluid.key(), 200));
    let same = VeinWaypoint::from_node(&fluid, 200);
    assert!(tomb.get(&fluid.key()).unwrap().merged(&same).active);
    assert!(tomb.remove(&ruin.key(), 500));
    a.merge(&tomb);
    assert!(!a.get(&ruin.key()).unwrap().active);
    assert_eq!(a.active_len(), 2);
}

#[test]
fn pin_codec_rejects_malformed_payloads_and_invalid_apply() {
    let site = SiteKey {
        kind: Dep,
        pos: [-3_000_000_000_000, 64, 9_000_000_000_000],
    };
    let mut overlay = OverlayLayer::default();
    overlay.upsert(mk(Dep, site.pos, "silver", &[], 9, Pending));

    let pin = VeinPinAction::Pin {
        site,
        label: Some("北坡银脉".into()),
        at_ms: 500,
    };
    let bytes = pin.encode().unwrap();
    assert_eq!(VeinPinAction::decode(&bytes).unwrap(), pin);

    let mut book = VeinWaypointBook::default();
    assert!(pin.apply_to_book(&mut book, &overlay).unwrap());
    assert!(!VeinPinAction::Unpin { site, at_ms: 400 }
        .apply_to_book(&mut book, &overlay)
        .unwrap());
    let unpin_bytes = VeinPinAction::Unpin { site, at_ms: 800 }.encode().unwrap();
    assert!(VeinPinAction::decode(&unpin_bytes)
        .unwrap()
        .apply_to_book(&mut book, &overlay)
        .unwrap());
    assert!(book.is_empty());

    assert!(VeinPinAction::decode(&[]).is_err());
    assert!(VeinPinAction::decode(&bytes[..3]).is_err());
    assert!(VeinPinAction::decode(&bytes[..bytes.len() - 1]).is_err());
    for (idx, val) in [(0, b'X'), (4, 99), (5, 2), (6, 9), (31, 2)] {
        let mut bad = bytes.clone();
        bad[idx] = val;
        assert!(VeinPinAction::decode(&bad).is_err(), "offset {idx}");
    }
    let mut trailing = bytes;
    trailing.push(0x01);
    assert!(VeinPinAction::decode(&trailing).is_err());

    for bad_label in ["", "   ", "a\nb", &"x".repeat(MAX_PIN_LABEL_LEN + 1)] {
        let bad = VeinPinAction::Pin {
            site,
            label: Some(bad_label.into()),
            at_ms: 600,
        };
        assert!(bad.validate().is_err() && bad.encode().is_err());
    }
    let missing = VeinPinAction::Pin {
        site: SiteKey {
            kind: Ruin,
            pos: [1, 2, 3],
        },
        label: None,
        at_ms: 900,
    };
    assert!(missing.apply_to_book(&mut book, &overlay).is_err());
}
