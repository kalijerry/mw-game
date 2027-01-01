//! Cross-module wiring tests for `mw-rack-site` (`part`, `site`, `codec`, `mw-rack`, `mw-world`).

use mw_rack::{Catalog, Tier, MAX_CACHE_KINDS, MAX_INDEX_POINTS, SLOTS_PER_BLOCK};
use mw_rack_site::{Cabinets, LoadError, Part, Refusal};
use mw_world::{coord, BlockPos, Coord};

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn part(item: &str) -> Part {
    Part::from_item(item).expect("known builtin part")
}

fn assert_same_multiset(actual: &[Part], expected: &[Part]) {
    assert_eq!(actual.len(), expected.len(), "part count mismatch");
    for item in expected {
        let count = |xs: &[Part]| xs.iter().filter(|p| *p == item).count();
        assert_eq!(count(actual), count(expected), "mismatch for {item:?}");
    }
}

#[test]
fn large_64bit_coords_order_determinism_and_codec_roundtrip() {
    let far_neg = pos(i64::MIN / 4, -10, i64::MIN / 3);
    let mid = pos(1_000_000_000_000, 5, -2_000_000_000_000);
    let far_pos = pos(i64::MAX / 4, i64::MAX / 5, i64::MAX / 3);

    let mut a = Cabinets::new();
    for p in [far_pos, mid, far_neg] {
        a.place(p);
    }
    a.insert(far_neg, 0, part("rack_unit_index")).unwrap();
    a.insert(mid, 1, part("rack_server")).unwrap();
    a.insert(mid, 1, part("rack_cpu_t2")).unwrap();
    a.insert(far_pos, 0, Part::Appliance("extra:beacon_unit".into()))
        .unwrap();

    let mut b = Cabinets::new();
    for p in [far_neg, far_pos, mid] {
        b.place(p);
    }
    b.insert(far_pos, 0, Part::Appliance("extra:beacon_unit".into()))
        .unwrap();
    b.insert(mid, 1, part("rack_server")).unwrap();
    b.insert(mid, 1, part("rack_cpu_t2")).unwrap();
    b.insert(far_neg, 0, part("rack_unit_index")).unwrap();

    assert_eq!(
        a.positions().collect::<Vec<_>>(),
        vec![far_neg, mid, far_pos]
    );
    assert_eq!(
        a.positions().collect::<Vec<_>>(),
        b.positions().collect::<Vec<_>>()
    );
    assert_eq!(a.save(), b.save());

    let loaded = Cabinets::load(&a.save()).expect("valid 64-bit archive");
    assert_eq!(loaded, a);
    assert!(loaded.contains(far_neg) && loaded.contains(mid) && loaded.contains(far_pos));
    assert_eq!(loaded.view(far_pos).unwrap().base, far_pos);
}

#[test]
fn place_is_idempotent_and_failed_ops_preserve_state() {
    let base = pos(coord(10), coord(20), coord(30));
    let missing = pos(coord(99), coord(20), coord(30));
    let mut site = Cabinets::new();
    site.place(base);
    for item in [
        "rack_server",
        "rack_cpu_t1",
        "rack_mem_t2",
        "rack_soft_scheduler",
    ] {
        site.insert(base, 0, part(item)).unwrap();
    }
    site.insert(base, 1, part("rack_unit_cache")).unwrap();

    let snapshot = site.clone();
    site.place(base);
    assert_eq!(site, snapshot);
    assert_eq!(site.remove(missing), Vec::new());
    assert_eq!(site.take(missing, 0), Vec::new());
    assert_eq!(site.take(base, SLOTS_PER_BLOCK), Vec::new());

    let cases = [
        (missing, 0, "rack_server", Refusal::NoSlot),
        (base, SLOTS_PER_BLOCK, "rack_server", Refusal::NoSlot),
        (base, 0, "rack_mem_t3", Refusal::Occupied),
        (base, 0, "rack_soft_index", Refusal::Occupied),
        (base, 1, "rack_cpu_t1", Refusal::NeedsServer),
        (base, 1, "rack_mem_t1", Refusal::NeedsServer),
        (base, 1, "rack_soft_cache", Refusal::NeedsServer),
    ];
    for (p, idx, item, expected) in cases {
        assert_eq!(site.insert(p, idx, part(item)), Err(expected));
    }
    assert_eq!(site, snapshot);
}

#[test]
fn empty_slot_rejects_server_components_before_chassis() {
    let base = pos(0, 0, 0);
    let mut site = Cabinets::new();
    site.place(base);
    for item in ["rack_cpu_t1", "rack_mem_t2", "rack_soft_forecast"] {
        assert_eq!(site.insert(base, 0, part(item)), Err(Refusal::NeedsServer));
    }
    assert_eq!(site.take(base, 0), Vec::new());
}

#[test]
fn six_block_column_conservation_and_regrouping_on_teardown() {
    let (x, z) = (coord(7), coord(-12));
    let mut site = Cabinets::new();
    for y in 0..6 {
        site.place(pos(x, coord(y), z));
    }

    let low = site.view(pos(x, coord(2), z)).unwrap();
    let high = site.view(pos(x, coord(5), z)).unwrap();
    assert_eq!((low.base, low.height), (pos(x, 0, z), 3));
    assert_eq!((high.base, high.height), (pos(x, coord(3), z), 3));

    let placements: &[(Coord, usize, &[&str])] = &[
        (0, 0, &["rack_unit_index"]),
        (2, 3, &["rack_server", "rack_cpu_t3", "rack_soft_index"]),
        (1, 5, &["rack_server", "rack_mem_t2"]),
        (3, 0, &["rack_unit_process_4"]),
        (
            5,
            2,
            &[
                "rack_server",
                "rack_cpu_t1",
                "rack_mem_t3",
                "rack_soft_cache",
            ],
        ),
        (4, 5, &["rack_unit_camera"]),
    ];
    let mut installed = Vec::new();
    for &(via_y, slot_idx, items) in placements {
        for item in items {
            let p = part(item);
            site.insert(pos(x, via_y, z), slot_idx, p.clone()).unwrap();
            installed.push(p);
        }
    }

    let mut removed = Vec::new();
    for y in [coord(4), coord(0), coord(5), coord(2), coord(3), coord(1)] {
        removed.extend(site.remove(pos(x, y, z)));
        if y == 4 {
            assert_eq!(site.view(pos(x, coord(3), z)).unwrap().height, 1);
            assert_eq!(site.view(pos(x, coord(5), z)).unwrap().height, 1);
        }
        if y == 0 {
            let v = site.view(pos(x, coord(2), z)).unwrap();
            assert_eq!((v.base, v.height), (pos(x, coord(1), z), 3));
        }
    }

    assert_same_multiset(&removed, &installed);
    assert_eq!(site.positions().count(), 0);
}

#[test]
fn part_parsing_handles_prefix_invalid_tiers_and_unknown_ids() {
    assert_eq!(Part::from_item("base:rack_server"), Some(Part::Chassis));
    assert_eq!(
        Part::from_item("base:rack_cpu_t2"),
        Some(Part::Cpu(Tier::Two))
    );
    assert_eq!(
        Part::from_item("base:rack_mem_t3"),
        Some(Part::Memory(Tier::Three))
    );
    assert_eq!(
        Part::from_item("base:rack_unit_load"),
        Some(Part::Appliance("base:load_unit".into()))
    );
    assert_eq!(
        Part::from_item("base:rack_soft_recorder"),
        Some(Part::Software("base:recorder".into()))
    );

    for bad in [
        "",
        "base: rack_cpu_t0 rack_cpu_t4 rack_cpu_t rack_cpu_tabc",
        "rack_mem_t0 rack_mem_t4 rack_unknown_item",
    ]
    .into_iter()
    .flat_map(|row| {
        if row.is_empty() {
            vec![""]
        } else {
            row.split(' ').collect()
        }
    }) {
        assert_eq!(Part::from_item(bad), None, "expected None for {bad:?}");
    }

    assert_eq!(Part::Appliance("extra:unit".into()).item_name(), None);
    assert_eq!(Part::Software("extra:soft".into()).item_name(), None);
}

#[test]
fn totals_clamp_limits_and_combine_powered_and_unpowered_stacks() {
    let catalog = Catalog::builtin();
    let s1 = [pos(0, 0, 0), pos(0, 1, 0), pos(0, 2, 0)];
    let s2 = [
        pos(coord(4), 0, 0),
        pos(coord(4), 1, 0),
        pos(coord(4), 2, 0),
    ];
    let ghost = pos(coord(99), coord(99), coord(99));

    let mut site = Cabinets::new();
    for p in s1.into_iter().chain(s2) {
        site.place(p);
    }
    for idx in 0..6 {
        site.insert(s1[0], idx, part("rack_unit_index")).unwrap();
    }
    for idx in 0..4 {
        site.insert(s2[0], idx, part("rack_unit_cache")).unwrap();
    }
    for item in [
        "rack_server",
        "rack_cpu_t1",
        "rack_mem_t3",
        "rack_soft_cache",
    ] {
        site.insert(s2[0], 4, part(item)).unwrap();
    }
    site.insert(s2[0], 5, part("rack_unit_index")).unwrap();

    // Duplicate members from the same stack plus an unregistered coordinate.
    let members = [s1[2], s1[0], s1[1], s2[1], s2[2], ghost];
    let mixed = site.totals(&catalog, members, |p| p == s1[1]);
    assert_eq!(
        (mixed.index_points, mixed.cache_kinds),
        (MAX_INDEX_POINTS, MAX_CACHE_KINDS)
    );

    // Unpowered: index_points = (6*2 + 2) / 2 = 7; cache_kinds = min((4*8 + 24) / 2, 24) = 24.
    let unpowered = site.totals(&catalog, members, |_| false);
    assert_eq!(
        (unpowered.index_points, unpowered.cache_kinds),
        (7, MAX_CACHE_KINDS)
    );

    let powered = site.totals(&catalog, members, |p| p == s1[0] || p == s2[2]);
    assert_eq!(
        (powered.index_points, powered.cache_kinds),
        (MAX_INDEX_POINTS, MAX_CACHE_KINDS)
    );
    assert!(powered.power > 0);
    assert_eq!(powered.power, unpowered.power);
}

#[test]
fn codec_rejects_malformed_archives_and_displays_errors() {
    assert_eq!(Cabinets::load(&[]), Err(LoadError::Version));
    assert_eq!(Cabinets::load(&[0xff, 0xfe]), Err(LoadError::Version));
    assert_eq!(Cabinets::load(b"rack 2\n"), Err(LoadError::Version));
    assert_eq!(Cabinets::load(b"rack 1\n"), Ok(Cabinets::new()));

    let bad_lines: &[(&[u8], usize)] = &[
        (b"rack 1\nfoo 0 0 - -\n", 2),
        (b"rack 1\n99999999999999999999999 0 0 - -\n", 2),
        (b"rack 1\n0 0 0 x,bad -\n", 2),
        (b"rack 1\n0 0 0 s,4,0,- -\n", 2),
        (b"rack 1\n0 0 0 s,0,9,- -\n", 2),
        (b"rack 1\n0 0 0 - - -\n", 2),
        (b"rack 1\n0 0 0 - -\n1 2 3 -\n", 3),
    ];
    for &(raw, expected_line) in bad_lines {
        let err = Cabinets::load(raw).expect_err("malformed line must fail");
        assert_eq!(err, LoadError::Line(expected_line));
        assert!(!err.to_string().is_empty());
    }
    assert!(!LoadError::Version.to_string().is_empty());

    let mut site = Cabinets::new();
    let p = pos(coord(-1), coord(2), coord(-3));
    site.place(p);
    site.insert(p, 0, Part::Appliance("extra:mod_unit".into()))
        .unwrap();
    site.insert(p, 1, part("rack_server")).unwrap();
    site.insert(p, 1, Part::Software("extra:mod_soft".into()))
        .unwrap();
    assert_eq!(Cabinets::load(&site.save()).unwrap(), site);
}
