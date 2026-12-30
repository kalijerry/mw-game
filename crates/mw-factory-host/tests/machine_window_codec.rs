//! 机器窗口内容的规范编码：往返、拒绝截断与多余字节、拒绝未知版本。

use mw_factory_host::PumpedReadout;
use mw_factory_host::{GeneratorWindow, MachineWindow, MissingRow, RecipeRow, WindowState};

fn sample() -> MachineWindow {
    MachineWindow {
        rev: 0x0102_0304_0506_0708,
        state: WindowState::Idle,
        reason: 3,
        reason_item: "copper_ore".into(),
        missing: vec![MissingRow {
            key: "water".into(),
            fluid: true,
            have: 1,
            need: 500,
        }],
        progress: (40, 100),
        energy: 12_345,
        inputs: vec![("copper_ore".into(), 3)],
        outputs: vec![("copper_dust".into(), 6), ("slag".into(), 1)],
        generator: Some(GeneratorWindow {
            output: (5, 20),
            free: false,
            fuel: (7000, 9000),
            fuel_items: vec![("coal".into(), 4000)],
        }),
        recipes: vec![
            RecipeRow {
                id: 7,
                inputs: vec![("iron_ingot".into(), 2)],
                outputs: vec![("gear".into(), 1)],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
            RecipeRow {
                id: 9,
                inputs: vec![],
                outputs: vec![("slag".into(), 4)],
                fluid_inputs: vec![],
                fluid_outputs: vec![],
            },
        ],
        choice: Some(9),
        must_pick: false,
        valve: Some((200_000, 200_000, 300_000)),
        meter: None,
        outages: None,
        pumped: None,
        faces: 0x0c01,
        feed: mw_factory_host::PowerFeed::Drive,
        tanks: Vec::new(),
        page: Vec::new(),
        process: None,
    }
}

#[test]
fn a_window_round_trips_with_and_without_a_generator() {
    let w = sample();
    assert_eq!(MachineWindow::decode(&w.encode()).unwrap(), w);
    let plain = MachineWindow {
        generator: None,
        state: WindowState::Running,
        reason: 0,
        reason_item: String::new(),
        recipes: vec![],
        choice: None,
        must_pick: false,
        ..sample()
    };
    assert_eq!(MachineWindow::decode(&plain.encode()).unwrap(), plain);
    let meter = MachineWindow {
        meter: Some(mw_factory_host::MeterReadout {
            power: 20,
            totals: [200, 600, 700, u64::MAX],
            health: mw_factory_host::GridHealth {
                demand: 40,
                short: 10,
                shed: Some(mw_factory_host::PowerClass::Background),
            },
        }),
        ..sample()
    };
    assert_eq!(MachineWindow::decode(&meter.encode()).unwrap(), meter);
}

#[test]
fn the_header_is_version_state_reason_then_the_revision() {
    let bytes = sample().encode();
    assert_eq!(&bytes[..3], &[14, 2, 3]);
    assert_eq!(&bytes[3..11], &0x0102_0304_0506_0708u64.to_le_bytes());
}

#[test]
fn truncated_extended_and_unknown_frames_are_rejected() {
    let bytes = sample().encode();
    for cut in 0..bytes.len() {
        assert!(MachineWindow::decode(&bytes[..cut]).is_err(), "cut {cut}");
    }
    assert!(MachineWindow::decode(&[&bytes[..], &[0]].concat()).is_err());
    let mut wrong_version = bytes.clone();
    wrong_version[0] = 9;
    assert!(MachineWindow::decode(&wrong_version).is_err());
    let mut wrong_state = bytes;
    wrong_state[1] = 7;
    assert!(MachineWindow::decode(&wrong_state).is_err());
}

#[test]
fn the_recipe_choice_flag_keeps_must_pick_and_rejects_unknown_bits() {
    let plain = MachineWindow {
        generator: None,
        recipes: vec![],
        choice: None,
        must_pick: false,
        valve: None,
        meter: None,
        ..sample()
    };
    let mut bytes = plain.encode();
    // 尾部依次是：选择标记（1）、选择编号（4）、配方条数（2）、阀门标记（1）、阀门三个数（24）、
    // 计量表标记（1）、读数、四段累计、供需与受影响档位（57）、断电记录标记（1）、条数（1）、蓄能站标记（1）、小储罐个数（1）、专用页面长度（4）、工艺结构标记（1）；
    // 没有配方、阀门、计量表、记录仪、小储罐、专用页面和工艺结构时尾部正好 99 字节。
    let flag = bytes.len() - 99;
    assert_eq!(&bytes[flag..], &[0; 99]);
    bytes[flag] = 2;
    let picky = MachineWindow::decode(&bytes).unwrap();
    assert!(picky.must_pick && picky.choice.is_none());
    bytes[flag] = 4;
    assert!(MachineWindow::decode(&bytes).is_err());
}

#[test]
fn the_valve_flag_is_zero_or_one() {
    let mut bytes = MachineWindow {
        valve: None,
        meter: None,
        ..sample()
    }
    .encode();
    let flag = bytes.len() - 92;
    assert_eq!(bytes[flag], 0);
    bytes[flag] = 2;
    assert!(MachineWindow::decode(&bytes).is_err());
}

#[test]
fn the_meter_flag_is_zero_or_one() {
    let mut bytes = MachineWindow {
        meter: None,
        ..sample()
    }
    .encode();
    let flag = bytes.len() - 67;
    assert_eq!(bytes[flag], 0);
    bytes[flag] = 2;
    assert!(MachineWindow::decode(&bytes).is_err());
}

#[test]
fn outage_rows_round_trip_and_bad_flags_are_rejected() {
    let row = mw_factory_host::OutageRow {
        age_ms: 5_000,
        pos: [-1, 2, 3],
        blackout: true,
    };
    for rows in [vec![], vec![row; 8]] {
        let w = MachineWindow {
            outages: Some(rows),
            ..sample()
        };
        assert_eq!(MachineWindow::decode(&w.encode()).unwrap(), w);
    }
    let too_many = MachineWindow {
        outages: Some(vec![row; 9]),
        ..sample()
    };
    assert!(MachineWindow::decode(&too_many.encode()).is_err());
}

#[test]
fn pumped_readout_round_trips() {
    let w = MachineWindow {
        pumped: Some(PumpedReadout {
            formed: true,
            water: 100,
            head: 10,
            stored_units: 720,
            max_units: 9_000,
            round_trip_permille: 720,
        }),
        ..sample()
    };
    assert_eq!(MachineWindow::decode(&w.encode()).unwrap(), w);
}

#[test]
fn side_tanks_round_trip() {
    let tank = |output, fluid: &str| mw_factory_host::SideTank {
        output,
        fluid: fluid.into(),
        amount: 250,
        capacity: 4000,
    };
    let w = MachineWindow {
        tanks: vec![tank(false, "water"), tank(true, "")],
        ..sample()
    };
    assert_eq!(MachineWindow::decode(&w.encode()).unwrap(), w);
}

#[test]
fn a_page_rides_at_the_end_and_a_short_one_is_rejected() {
    let w = MachineWindow {
        page: vec![7, 8, 9],
        ..sample()
    };
    let bytes = w.encode();
    assert_eq!(MachineWindow::decode(&bytes).unwrap(), w);
    assert!(MachineWindow::decode(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn process_window_round_trips_and_rejects_bad_flags() {
    let w = MachineWindow {
        process: Some(mw_factory_host::ProcessWindow {
            formed: false,
            segments: 5,
            slots: 3,
            particle_array_running_cells: None,
            stall: 1,
            supply_buf: 4,
            issues: vec![mw_factory_host::ProcessIssueRow {
                pos: [-2, 1, 3],
                expected: "base:shell_t1".into(),
                found: "base:stone".into(),
            }],
            ports: vec![mw_factory_host::ProcessPortRow {
                kind: 2,
                index: 1,
                pos: [-1, 1, 0],
                contents: vec![("water".into(), 500, true)],
            }],
        }),
        ..sample()
    };
    let bytes = w.encode();
    assert_eq!(MachineWindow::decode(&bytes).unwrap(), w);
    for cut in 0..bytes.len() {
        assert!(MachineWindow::decode(&bytes[..cut]).is_err(), "cut {cut}");
    }
    // 非法枚举、标记及超上限数量都必须拒绝。
    let p0 = MachineWindow {
        process: None,
        ..w.clone()
    }
    .encode()
    .len()
        - 1;
    let mut bad_present = bytes.clone();
    bad_present[p0] = 3;
    assert!(MachineWindow::decode(&bad_present).is_err());
    let mut bad_formed = bytes.clone();
    bad_formed[p0 + 1] = 2;
    assert!(MachineWindow::decode(&bad_formed).is_err());
    let mut bad_stall = bytes.clone();
    bad_stall[p0 + 10] = 8;
    assert!(MachineWindow::decode(&bad_stall).is_err());
    let mut bad_issues = bytes.clone();
    bad_issues[p0 + 15] = 65;
    assert!(MachineWindow::decode(&bad_issues).is_err());
    let mut bad_fluid = bytes.clone();
    let qty_at = bytes
        .windows(4)
        .rposition(|s| s == 500u32.to_le_bytes())
        .unwrap();
    bad_fluid[qty_at + 4] = 2;
    assert!(MachineWindow::decode(&bad_fluid).is_err());
    let port_n_at = MachineWindow {
        process: Some(mw_factory_host::ProcessWindow {
            ports: Vec::new(),
            ..w.process.clone().unwrap()
        }),
        ..w.clone()
    }
    .encode()
    .len()
        - 1;
    let mut bad_kind = bytes.clone();
    bad_kind[port_n_at + 1] = 7;
    assert!(MachineWindow::decode(&bad_kind).is_err());
    let mut bad_ports = bytes.clone();
    bad_ports[port_n_at] = 65;
    assert!(MachineWindow::decode(&bad_ports).is_err());
    let mut array = w;
    array.process.as_mut().unwrap().particle_array_running_cells = Some(0);
    let bytes = array.encode();
    assert_eq!(MachineWindow::decode(&bytes).unwrap(), array);
}
