//! 束线模组层管线/节点联动、编解码拒收、步长无关确定性及 64 位远坐标隔离集成测试。

use mw_beam::{Fault, Reject, Terminal};
use mw_mod_beam::{BeamSite, Cell, Why, MANIFEST};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Coord, Registry, WorldEvent, AIR};

const NAMES: [(&str, Cell); 16] = [
    ("p", Cell::ProtonSource),
    ("e", Cell::ElectronSource),
    ("pipe", Cell::Pipe),
    ("cav", Cell::Cavity),
    ("quad", Cell::Quad),
    ("bend1", Cell::Bend(1)),
    ("bend2", Cell::Bend(2)),
    ("junction", Cell::Junction),
    ("implant", Cell::End(Terminal::Implant)),
    ("litho", Cell::End(Terminal::Lithography)),
    ("isotope", Cell::End(Terminal::Isotope)),
    ("radio", Cell::End(Terminal::Radiography)),
    ("heavy", Cell::End(Terminal::Heavy)),
    ("anti", Cell::End(Terminal::Antimatter)),
    ("pump", Cell::Pump),
    ("power", Cell::Power),
];

fn make_registry() -> Registry {
    let mut reg = Registry::new();
    for (name, _) in NAMES {
        reg.register(BlockDef::solid(&format!("base:{name}"), 0))
            .unwrap();
    }
    reg.register(BlockDef::solid("base:stone", 0)).unwrap();
    reg
}

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn set_ev(reg: &Registry, p: BlockPos, name: &str) -> WorldEvent {
    let new = reg.lookup(&format!("base:{name}")).unwrap();
    WorldEvent::BlockChanged {
        pos: p,
        old: AIR,
        new,
    }
}

fn clear_ev(p: BlockPos) -> WorldEvent {
    WorldEvent::BlockChanged {
        pos: p,
        old: AIR,
        new: AIR,
    }
}

fn lay(reg: &Registry, items: &[(BlockPos, &str)]) -> BeamSite {
    let mut site = BeamSite::new(reg, &NAMES);
    let evs: Vec<_> = items.iter().map(|&(p, n)| set_ev(reg, p, n)).collect();
    site.apply(&evs);
    site
}

#[test]
fn manifest_and_registry_wiring() {
    assert_eq!(MANIFEST.id, "beam");
    assert_eq!(MANIFEST.namespaces, &["beam"]);
    assert!(MANIFEST.deps.is_empty());
    assert!(MANIFEST.conflicts.is_empty());

    let reg = make_registry();
    let mut names_with_missing = NAMES.to_vec();
    names_with_missing.push(("nonexistent_block", Cell::Pipe));
    let mut site = BeamSite::new(&reg, &names_with_missing);

    assert!(!site.apply(&[set_ev(&reg, pos(0, 0, 0), "stone")]));
    assert!(site.apply(&[set_ev(&reg, pos(0, 0, 0), "p")]));
    assert!(!site.apply(&[set_ev(&reg, pos(0, 0, 0), "p")]));
    assert!(site.is_source(pos(0, 0, 0)));
    assert!(!site.is_source(pos(1, 0, 0)));

    assert!(site.apply(&[set_ev(&reg, pos(0, 0, 0), "e")]));
    assert!(site.is_source(pos(0, 0, 0)));

    assert!(site.apply(&[set_ev(&reg, pos(1, 0, 0), "implant")]));
    assert!(!site.is_source(pos(1, 0, 0)));
    assert!(site.terminals().contains(&pos(1, 0, 0)));

    assert!(site.apply(&[clear_ev(pos(1, 0, 0))]));
    assert!(!site.apply(&[clear_ev(pos(1, 0, 0))]));
    assert!(!site.terminals().contains(&pos(1, 0, 0)));
}

#[test]
fn bend_routing_and_power_reach_wiring() {
    let reg = make_registry();
    let base = vec![
        (pos(0, 0, 0), "p"),
        (pos(1, 0, 0), "quad"),
        (pos(2, 0, 0), "cav"),
        (pos(3, 0, 0), "cav"),
        (pos(4, 0, 0), "pipe"),
        (pos(5, 0, 0), "bend1"),
        (pos(5, 0, 1), "implant"),
        (pos(2, 0, -1), "pump"),
        (pos(2, 0, 1), "power"),
    ];

    // Power at distance 3 (outside REACH=2) leaves bend unpowered.
    let mut far_power = base.clone();
    far_power.push((pos(5, 3, 0), "power"));
    assert_eq!(
        lay(&reg, &far_power).status()[&pos(5, 0, 1)],
        Err(Why::NoLine)
    );

    // Power at vertical offset +2 (inside REACH=2) energizes the bend and routes
    // the beam into the terminal, where mw-beam rejects a bend outside a ring.
    let mut near_power = base.clone();
    near_power.push((pos(5, 2, 0), "power"));
    assert_eq!(
        lay(&reg, &near_power).status()[&pos(5, 0, 1)],
        Err(Why::Ring(Fault::BendOutsideRing))
    );

    // Connecting both perpendicular sides makes the bend ambiguous and stops trace.
    let mut ambiguous = near_power;
    ambiguous.push((pos(5, 0, -1), "pipe"));
    assert_eq!(
        lay(&reg, &ambiguous).status()[&pos(5, 0, 1)],
        Err(Why::NoLine)
    );
}

#[test]
fn multi_source_priority_and_unlinked_terminal() {
    let reg = make_registry();
    let items = vec![
        // West line: unpowered cavities deliver too soft a beam to implant.
        (pos(-4, 0, 0), "p"),
        (pos(-3, 0, 0), "quad"),
        (pos(-2, 0, 0), "cav"),
        (pos(-1, 0, 0), "cav"),
        (pos(0, 0, 0), "implant"),
        // Unlinked terminal stays NoLine.
        (pos(50, 0, 50), "litho"),
    ];
    let mut site = lay(&reg, &items);
    let before = site.status();
    assert_eq!(
        before[&pos(0, 0, 0)],
        Err(Why::Beam(Reject::TooSoft { least: 10 }))
    );
    assert_eq!(before[&pos(50, 0, 50)], Err(Why::NoLine));

    // Add a powered east line feeding the same terminal; usable beam wins.
    let east = [
        set_ev(&reg, pos(4, 0, 0), "p"),
        set_ev(&reg, pos(3, 0, 0), "quad"),
        set_ev(&reg, pos(2, 0, 0), "cav"),
        set_ev(&reg, pos(1, 0, 0), "cav"),
        set_ev(&reg, pos(2, 0, 1), "pump"),
        set_ev(&reg, pos(2, 0, -1), "power"),
    ];
    assert!(site.apply(&east));
    assert_eq!(site.status()[&pos(0, 0, 0)], Ok(1000));
}

#[test]
fn codec_roundtrip_and_invalid_payloads_rejected() {
    let reg = make_registry();
    let mut items: Vec<_> = NAMES
        .iter()
        .enumerate()
        .map(|(i, &(name, _))| (pos(i as Coord + 10, 0, 0), name))
        .collect();
    items.extend([
        (pos(0, 0, 0), "p"),
        (pos(1, 0, 0), "quad"),
        (pos(2, 0, 0), "cav"),
        (pos(3, 0, 0), "cav"),
        (pos(4, 0, 0), "implant"),
        (pos(2, 0, 1), "pump"),
        (pos(2, 0, -1), "power"),
    ]);
    let site = lay(&reg, &items);
    let saved = site.save();

    let mut restored = BeamSite::new(&reg, &NAMES);
    restored.load(&saved).unwrap();
    assert_eq!(restored.status(), site.status());
    assert_eq!(restored.terminals(), site.terminals());
    assert_eq!(restored.save(), saved);

    // Every malformed payload must return Err and leave restored state untouched.
    let mut wrong_version = saved.clone();
    wrong_version[0] = 250;

    let mut truncated_header = saved.clone();
    truncated_header.truncate(3);

    let mut truncated_body = saved.clone();
    truncated_body.truncate(saved.len() - 1);

    let mut trailing_bytes = saved.clone();
    trailing_bytes.push(0);

    let mut invalid_cell_code = saved.clone();
    if let Some(last) = invalid_cell_code.last_mut() {
        *last = 200;
    }

    let bad_payloads: [&[u8]; 6] = [
        &[],
        &wrong_version,
        &truncated_header,
        &truncated_body,
        &trailing_bytes,
        &invalid_cell_code,
    ];
    for bad in bad_payloads {
        assert!(restored.load(bad).is_err());
        assert_eq!(restored.status(), site.status());
        assert_eq!(restored.terminals(), site.terminals());
        assert_eq!(restored.save(), saved);
    }
}

#[test]
fn step_order_independence_and_determinism() {
    let reg = make_registry();
    let items = vec![
        (pos(0, 0, 0), "p"),
        (pos(1, 0, 0), "quad"),
        (pos(2, 0, 0), "cav"),
        (pos(3, 0, 0), "cav"),
        (pos(4, 0, 0), "junction"),
        (pos(5, 0, 0), "implant"),
        (pos(4, 0, 1), "implant"),
        (pos(2, 0, 1), "pump"),
        (pos(2, 0, -1), "power"),
    ];
    let batch_site = lay(&reg, &items);

    let mut stepped_site = BeamSite::new(&reg, &NAMES);
    stepped_site.apply(&[set_ev(&reg, pos(99, 0, 99), "isotope")]);
    stepped_site.apply(&[clear_ev(pos(99, 0, 99))]);
    for &(p, name) in items.iter().rev() {
        stepped_site.apply(&[set_ev(&reg, p, name)]);
    }

    assert_eq!(stepped_site.status(), batch_site.status());
    assert_eq!(stepped_site.terminals(), batch_site.terminals());
    assert_eq!(stepped_site.save(), batch_site.save());
}

#[test]
fn far_coord_64bit_isolation() {
    let reg = make_registry();
    let pos_a: Coord = 1_000_000_000_000;
    let pos_b: Coord = -1_000_000_000_000;

    let items = vec![
        // Powered line at positive 64-bit far coordinate.
        (pos(pos_a, 0, pos_a), "p"),
        (pos(pos_a + 1, 0, pos_a), "quad"),
        (pos(pos_a + 2, 0, pos_a), "cav"),
        (pos(pos_a + 3, 0, pos_a), "cav"),
        (pos(pos_a + 4, 0, pos_a), "implant"),
        (pos(pos_a + 2, 0, pos_a + 1), "pump"),
        (pos(pos_a + 2, 0, pos_a - 1), "power"),
        // Unpowered line at negative 64-bit far coordinate.
        (pos(pos_b, 0, pos_b), "p"),
        (pos(pos_b + 1, 0, pos_b), "quad"),
        (pos(pos_b + 2, 0, pos_b), "cav"),
        (pos(pos_b + 3, 0, pos_b), "cav"),
        (pos(pos_b + 4, 0, pos_b), "implant"),
    ];
    let mut site = lay(&reg, &items);

    let term_a = pos(pos_a + 4, 0, pos_a);
    let term_b = pos(pos_b + 4, 0, pos_b);
    let st = site.status();
    assert_eq!(st[&term_a], Ok(1000));
    assert_eq!(st[&term_b], Err(Why::Beam(Reject::TooSoft { least: 10 })));

    // Roundtrip preserves exact 64-bit coordinates.
    let mut loaded = BeamSite::new(&reg, &NAMES);
    loaded.load(&site.save()).unwrap();
    assert_eq!(loaded.status(), st);
    assert!(loaded.is_source(pos(pos_a, 0, pos_a)));
    assert!(loaded.is_source(pos(pos_b, 0, pos_b)));

    // Removing the negative far-coordinate source leaves the positive line intact.
    assert!(site.apply(&[clear_ev(pos(pos_b, 0, pos_b))]));
    let after = site.status();
    assert_eq!(after[&term_a], Ok(1000));
    assert_eq!(after[&term_b], Err(Why::NoLine));
}
