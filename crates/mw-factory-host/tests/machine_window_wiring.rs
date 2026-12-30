//! 化工反应器、分馏塔与分段装配等机器窗口快照的编解码集成测试。
//!
//! 覆盖结构持仓与状态字段一致性、分格罐附加载荷、64 位 `Coord` 安全坐标、
//! 微粒阵列运行单元边界以及损坏/截断/尾随/非法版本载荷拒收。

use mw_factory_host::*;
use mw_mod_structure::MAX_PARTICLE_ARRAY_CELLS;
use mw_world::Coord;

fn chemical_reactor_window() -> MachineWindow {
    let port = |kind: u8| ProcessPortRow {
        kind,
        index: if kind == 3 { 2 } else { 0 },
        pos: [10 + Coord::from(kind), 64, -8],
        contents: if matches!(kind, 2 | 3) {
            vec![("brine".into(), 1_000, true)]
        } else {
            vec![("polymer_flake".into(), 2, false)]
        },
    };
    let tank = |output: bool, fluid: &str, amount: u32| SideTank {
        output,
        fluid: fluid.into(),
        amount,
        capacity: 8_000,
    };
    MachineWindow {
        rev: 0x0A0B_0C0D_0E0F_1011,
        state: WindowState::Running,
        reason: 0,
        reason_item: String::new(),
        missing: Vec::new(),
        progress: (2_500, 10_000),
        energy: 480_000,
        inputs: vec![("catalyst_pellet".into(), 2)],
        outputs: vec![("polymer_flake".into(), 4)],
        generator: None,
        recipes: vec![RecipeRow {
            id: 42,
            inputs: vec![("catalyst_pellet".into(), 1)],
            outputs: vec![("polymer_flake".into(), 2)],
            fluid_inputs: vec![("brine".into(), 1_000), ("steam".into(), 500)],
            fluid_outputs: vec![("alkali_solution".into(), 800), ("waste_gas".into(), 200)],
        }],
        choice: Some(42),
        must_pick: true,
        valve: None,
        meter: Some(MeterReadout {
            power: 640,
            totals: [10, 200, 3_000, 40_000],
            health: GridHealth {
                demand: 640,
                short: 0,
                shed: Some(PowerClass::Protected),
            },
        }),
        outages: None,
        pumped: None,
        faces: 0x003F,
        feed: PowerFeed::Cable,
        tanks: vec![
            tank(false, "brine", 2_000),
            tank(true, "alkali_solution", 800),
        ],
        page: Vec::new(),
        process: Some(ProcessWindow {
            formed: true,
            segments: 3,
            slots: u32::from(MAX_PARTICLE_ARRAY_CELLS),
            particle_array_running_cells: Some(MAX_PARTICLE_ARRAY_CELLS),
            stall: 0x40 | 0b0010_0101,
            supply_buf: 12,
            issues: vec![ProcessIssueRow {
                pos: [10, 65, -7],
                expected: "base:reactor_casing".into(),
                found: String::new(),
            }],
            ports: (0..=6).map(port).collect(),
        }),
    }
}

fn encode_mwct1(fluids: &[&str], cells: &[(&str, u32)]) -> Vec<u8> {
    let put = |out: &mut Vec<u8>, s: &str| {
        out.extend((s.len() as u32).to_le_bytes());
        out.extend(s.as_bytes());
    };
    let mut out = b"MWCT1".to_vec();
    out.extend((fluids.len() as u32).to_le_bytes());
    fluids.iter().for_each(|k| put(&mut out, k));
    out.push(cells.len() as u8);
    cells.iter().for_each(|&(k, r)| {
        put(&mut out, k);
        out.extend(r.to_le_bytes());
    });
    out
}

#[test]
fn chemical_reactor_window_round_trips_and_tracks_fractionation_outlets() {
    let window = chemical_reactor_window();
    let bytes = window.encode();
    let decoded = MachineWindow::decode(&bytes).expect("chemical reactor window should decode");
    assert_eq!(decoded, window);

    let process = decoded.process.as_ref().expect("process window present");
    assert_eq!(process.ports.len(), 7);
    assert_eq!(
        process.particle_array_running_cells,
        Some(MAX_PARTICLE_ARRAY_CELLS)
    );

    let make_port = |kind: u8, index: u8| ProcessPortRow {
        kind,
        index,
        pos: [0, 64, 0],
        contents: Vec::new(),
    };
    assert!(process.fractionation_outlet_blocked(&make_port(3, 0)));
    assert!(!process.fractionation_outlet_blocked(&make_port(3, 1)));
    assert!(process.fractionation_outlet_blocked(&make_port(3, 2)));
    assert!(process.fractionation_outlet_blocked(&make_port(3, 3)));
    assert!(!process.fractionation_outlet_blocked(&make_port(3, 4)));
    assert!(!process.fractionation_outlet_blocked(&make_port(2, 0)));

    let mut unformed = process.clone();
    unformed.formed = false;
    assert!(!unformed.fractionation_outlet_blocked(&make_port(3, 0)));
}

#[test]
fn staged_assembly_forming_and_compartment_states_round_trip() {
    let page = encode_mwct1(&["brine", "steam"], &[("brine", 250), ("", 0)]);
    let settings = CompartmentTankSettings::decode(&page)
        .expect("valid MWCT1 payload")
        .expect("MWCT1 prefix recognized");
    assert_eq!(settings.fluids, vec!["brine", "steam"]);
    assert_eq!(settings.cells, vec![("brine".into(), 250), ("".into(), 0)]);
    assert_eq!(CompartmentTankSettings::decode(b"OTHER").unwrap(), None);
    assert!(CompartmentTankSettings::decode(&page[..page.len() - 1]).is_err());
    assert!(CompartmentTankSettings::decode(&[&page[..], &[0]].concat()).is_err());
    let mut bad_count = b"MWCT1".to_vec();
    bad_count.extend(999u32.to_le_bytes());
    assert!(CompartmentTankSettings::decode(&bad_count).is_err());

    for (reason, detail, has_missing) in [
        (ASSEMBLY_MISSING, "2", true),
        (ASSEMBLY_OCCUPIED, "3", false),
        (ASSEMBLY_OUTPUT_SPACE, "", false),
        (ASSEMBLY_LENGTH, "4", false),
        (FORMING_MISSING_MOLD, "die_plate", false),
        (FORMING_DRAINING, "1500", false),
        (FORMING_CHANGING, "750", false),
        (COMPARTMENT_TANK_READY, "", false),
        (COMPARTMENT_CELL_FULL, "1", false),
        (COMPARTMENT_CELL_MIXED, "2", false),
        (COMPARTMENT_AUTO_FULL, "", false),
        (COMPARTMENT_TANK_BROKEN, "", false),
    ] {
        let mut w = MachineWindow {
            state: WindowState::Idle,
            reason,
            reason_item: detail.into(),
            page: page.clone(),
            ..chemical_reactor_window()
        };
        if has_missing {
            w.missing.push(MissingRow {
                key: "iron_plate".into(),
                fluid: false,
                have: 1,
                need: 4,
            });
        }
        assert_eq!(MachineWindow::decode(&w.encode()).unwrap(), w);
    }
}

#[test]
fn sixty_four_bit_coords_round_trip_without_truncation() {
    let far_pos: Coord = 1_i64 << 40;
    let far_neg: Coord = -(1_i64 << 42);
    let mid_pos: Coord = (1_i64 << 35) + 77;
    let mut w = chemical_reactor_window();
    w.outages = Some(vec![OutageRow {
        age_ms: 99,
        pos: [far_pos, 128, far_neg],
        blackout: true,
    }]);
    let process = w.process.as_mut().unwrap();
    process.issues = vec![ProcessIssueRow {
        pos: [far_neg, -64, mid_pos],
        expected: "base:frame".into(),
        found: "base:air".into(),
    }];
    process.ports = vec![ProcessPortRow {
        kind: 2,
        index: 0,
        pos: [mid_pos, 0, far_pos],
        contents: vec![("steam".into(), 250, true)],
    }];
    let decoded = MachineWindow::decode(&w.encode()).unwrap();
    assert_eq!(decoded.outages.unwrap()[0].pos, [far_pos, 128, far_neg]);
    let p = decoded.process.unwrap();
    assert_eq!(p.issues[0].pos, [far_neg, -64, mid_pos]);
    assert_eq!(p.ports[0].pos, [mid_pos, 0, far_pos]);
}

#[test]
fn invalid_versions_tags_stall_masks_and_trailing_bytes_are_rejected() {
    let base = chemical_reactor_window();
    let bytes = base.encode();

    for bad_ver in [0u8, 13, 15, 255] {
        let mut frame = bytes.clone();
        frame[0] = bad_ver;
        assert!(MachineWindow::decode(&frame).is_err(), "ver {bad_ver}");
    }
    assert!(MachineWindow::decode(&[&bytes[..], &[0xAA]].concat()).is_err());

    let p0 = MachineWindow {
        process: None,
        ..base.clone()
    }
    .encode()
    .len()
        - 1;
    // Truncate every byte boundary inside the ProcessWindow section.
    for cut in p0..bytes.len() {
        assert!(MachineWindow::decode(&bytes[..cut]).is_err(), "cut {cut}");
    }
    // 微粒阵列运行单元数超过上限或超过工位数时必须拒收。
    let mut too_many = bytes.clone();
    *too_many.last_mut().unwrap() = MAX_PARTICLE_ARRAY_CELLS + 1;
    assert!(MachineWindow::decode(&too_many).is_err());
    let mut tight = base.clone();
    let tp = tight.process.as_mut().unwrap();
    (tp.slots, tp.particle_array_running_cells) = (1, Some(1));
    let mut over_slots = tight.encode();
    *over_slots.last_mut().unwrap() = 2;
    assert!(MachineWindow::decode(&over_slots).is_err());

    // 非法分馏塔满口掩码必须拒收。
    for (formed, segments, stall) in [
        (false, 3, 0x41),
        (true, 1, 0x41),
        (true, 6, 0x41),
        (true, 3, 0x40),
        (true, 3, 0x50),
        (true, 5, 0x60),
    ] {
        let mut bad = base.clone();
        let p = bad.process.as_mut().unwrap();
        (p.formed, p.segments, p.stall) = (formed, segments, stall);
        assert!(MachineWindow::decode(&bad.encode()).is_err());
    }
    // 非法 UTF-8 reason_item 必须拒收。
    let mut bad_utf8 = MachineWindow {
        reason_item: "x".into(),
        ..base.clone()
    }
    .encode();
    bad_utf8[13] = 0xFF;
    assert!(MachineWindow::decode(&bad_utf8).is_err());
    // 所有 PowerFeed、PowerClass 档位往返及非法动力来源标记拒收。
    for feed in [
        PowerFeed::Unneeded,
        PowerFeed::Cable,
        PowerFeed::Drive,
        PowerFeed::Loose,
    ] {
        let w = MachineWindow {
            feed,
            ..base.clone()
        };
        assert_eq!(MachineWindow::decode(&w.encode()).unwrap().feed, feed);
    }
    let mut bad_feed = bytes.clone();
    bad_feed[3 + 8 + 2 + 2 + 16 + 8 + 2] = 4;
    assert!(MachineWindow::decode(&bad_feed).is_err());
    for shed in [
        None,
        Some(PowerClass::Protected),
        Some(PowerClass::Normal),
        Some(PowerClass::Background),
    ] {
        let mut w = base.clone();
        w.meter.as_mut().unwrap().health.shed = shed;
        assert_eq!(
            MachineWindow::decode(&w.encode())
                .unwrap()
                .meter
                .unwrap()
                .health
                .shed,
            shed
        );
    }
}
