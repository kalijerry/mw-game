use mw_mine::{
    interval_ms, is_pillar, lacking, layer, sublevel_loses, Services, DRAIN_FROM, LAYER, SIDE,
    STARVED_FACTOR, VENT_FROM,
};

fn all_services() -> [Services; 16] {
    let mut list = [Services::default(); 16];
    for (bits, slot) in list.iter_mut().enumerate() {
        *slot = Services {
            fan: bits & 1 != 0,
            pump: bits & 2 != 0,
            hoist: bits & 4 != 0,
            crusher: bits & 8 != 0,
        };
    }
    list
}

fn cell(target_layer: u32, offset: u32) -> u32 {
    target_layer * LAYER + offset
}

#[test]
fn constants_and_default_services_contract() {
    assert_eq!(SIDE * SIDE, LAYER);
    const { assert!(VENT_FROM > 0) };
    const { assert!(DRAIN_FROM > VENT_FROM) };
    const { assert!(STARVED_FACTOR > 1) };
    assert_eq!(
        Services::default(),
        Services {
            fan: false,
            pump: false,
            hoist: false,
            crusher: false,
        }
    );
}

#[test]
fn layer_boundaries_and_u32_max() {
    assert_eq!(layer(0), 0);
    assert_eq!(layer(LAYER - 1), 0);
    assert_eq!(layer(LAYER), 1);

    for target in [
        0,
        1,
        VENT_FROM - 1,
        VENT_FROM,
        DRAIN_FROM - 1,
        DRAIN_FROM,
        96,
    ] {
        for offset in 0..LAYER {
            assert_eq!(layer(cell(target, offset)), target);
        }
    }

    assert_eq!(layer(u32::MAX), u32::MAX / LAYER);
}

#[test]
fn lacking_thresholds_across_all_service_combinations() {
    for s in all_services() {
        assert_eq!(lacking(0, s), (false, false));
        assert_eq!(lacking(cell(VENT_FROM - 1, LAYER - 1), s), (false, false));

        assert_eq!(lacking(cell(VENT_FROM, 0), s), (!s.fan, false));
        assert_eq!(lacking(cell(DRAIN_FROM - 1, LAYER - 1), s), (!s.fan, false));

        assert_eq!(lacking(cell(DRAIN_FROM, 0), s), (!s.fan, !s.pump));
        assert_eq!(lacking(cell(DRAIN_FROM + 40, 12), s), (!s.fan, !s.pump));
        assert_eq!(lacking(u32::MAX, s), (!s.fan, !s.pump));
    }
}

#[test]
fn open_pit_interval_is_always_base_regardless_of_services() {
    for base in [0, 1, 7, 2000, u64::MAX] {
        for s in all_services() {
            assert_eq!(interval_ms(base, 0, s), base);
            assert_eq!(interval_ms(base, LAYER - 1, s), base);
            assert_eq!(interval_ms(base, cell(VENT_FROM - 1, LAYER - 1), s), base);
        }
    }
}

#[test]
fn deep_interval_hoist_steps_every_eight_layers() {
    let supplied = Services {
        fan: true,
        pump: true,
        hoist: false,
        crusher: false,
    };
    let base = 2000;
    let step = base / 8;

    let mut prev = base;
    for band in 0_u32..6 {
        let start = VENT_FROM + band * 8;
        let expected = base + step * (u64::from(band) + 1);
        for depth in start..(start + 8) {
            let actual = interval_ms(base, cell(depth, 0), supplied);
            assert_eq!(actual, expected);
            assert!(actual >= prev);
            prev = actual;
        }
        assert_eq!(expected - base, step * (u64::from(band) + 1));
    }

    // Bases smaller than 8 truncate the per-band increment to zero.
    assert_eq!(interval_ms(7, cell(VENT_FROM + 24, 0), supplied), 7);
    assert_eq!(interval_ms(0, cell(DRAIN_FROM + 8, 0), supplied), 0);
}

#[test]
fn hoist_eliminates_depth_penalty_and_gates_crusher_bonus() {
    let hoisted = Services {
        fan: true,
        pump: true,
        hoist: true,
        crusher: false,
    };
    let crushed = Services {
        crusher: true,
        ..hoisted
    };
    let crusher_only = Services {
        hoist: false,
        ..crushed
    };
    let bare = Services {
        hoist: false,
        ..hoisted
    };

    for depth in [VENT_FROM, VENT_FROM + 7, DRAIN_FROM, DRAIN_FROM + 80] {
        let idx = cell(depth, 3);
        for base in [0, 1, 3, 4, 2000, 10_001] {
            assert_eq!(interval_ms(base, idx, hoisted), base);
            assert_eq!(interval_ms(base, idx, crushed), base - base / 4);
            assert_eq!(
                interval_ms(base, idx, crusher_only),
                interval_ms(base, idx, bare)
            );
            if base >= 4 {
                assert!(interval_ms(base, idx, crushed) < interval_ms(base, idx, hoisted));
            }
        }
    }
}

#[test]
fn starved_factor_multiplies_after_depth_and_crusher_adjustments() {
    let base = 2000;
    for depth in [VENT_FROM, VENT_FROM + 8, DRAIN_FROM, DRAIN_FROM + 16] {
        let idx = cell(depth, 5);
        for s in all_services() {
            let needs_any = lacking(idx, s) != (false, false);
            let satisfied = Services {
                fan: true,
                pump: true,
                ..s
            };
            let expected = if needs_any {
                interval_ms(base, idx, satisfied) * STARVED_FACTOR
            } else {
                interval_ms(base, idx, satisfied)
            };
            assert_eq!(interval_ms(base, idx, s), expected);
            assert_eq!(interval_ms(0, idx, s), 0);
        }
    }

    // Pump alone cannot replace ventilation in deep layers.
    let pump_only = Services {
        fan: false,
        pump: true,
        hoist: true,
        crusher: false,
    };
    assert_eq!(lacking(cell(VENT_FROM, 0), pump_only), (true, false));
    assert_eq!(
        interval_ms(base, cell(VENT_FROM, 0), pump_only),
        base * STARVED_FACTOR
    );

    // Fan alone satisfies the upper deep zone but not the drain zone.
    let fan_only = Services {
        fan: true,
        pump: false,
        hoist: true,
        crusher: false,
    };
    assert_eq!(lacking(cell(DRAIN_FROM - 1, 0), fan_only), (false, false));
    assert_eq!(interval_ms(base, cell(DRAIN_FROM - 1, 0), fan_only), base);
    assert_eq!(lacking(cell(DRAIN_FROM, 0), fan_only), (false, true));
    assert_eq!(
        interval_ms(base, cell(DRAIN_FROM, 0), fan_only),
        base * STARVED_FACTOR
    );
}

#[test]
fn room_and_pillar_geometry_and_layer_conservation() {
    for depth in [0, VENT_FROM, DRAIN_FROM, DRAIN_FROM + 10] {
        let mut pillars = 0_u32;
        let mut mined = 0_u32;
        for row in 0..SIDE {
            for col in 0..SIDE {
                let offset = row * SIDE + col;
                let idx = cell(depth, offset);
                let expected = row % 2 == 0 && col % 2 == 0;
                assert_eq!(is_pillar(idx), expected);
                assert_eq!(is_pillar(idx), is_pillar(offset));
                if expected {
                    pillars += 1;
                } else {
                    mined += 1;
                }
            }
        }
        assert_eq!(pillars, 9);
        assert_eq!(mined, 16);
        assert_eq!(pillars + mined, LAYER);
    }

    for (row, col) in [(0, 0), (0, 4), (2, 2), (4, 0), (4, 4)] {
        assert!(is_pillar(row * SIDE + col));
    }
}

#[test]
fn sublevel_loss_conservation_and_periodicity() {
    for start in (0_u32..300).step_by(3) {
        let mut lost = 0_u32;
        let mut recovered = 0_u32;
        for i in start..(start + 3) {
            if sublevel_loses(i) {
                lost += 1;
            } else {
                recovered += 1;
            }
        }
        assert_eq!(lost, 1);
        assert_eq!(recovered, 2);
        assert_eq!(lost + recovered, 3);
    }

    for base_layer in [0, VENT_FROM, DRAIN_FROM] {
        let mut total_lost = 0_u32;
        let mut total_recovered = 0_u32;
        for d in 0_u32..3 {
            let mut layer_lost = 0_u32;
            let mut layer_recovered = 0_u32;
            for offset in 0..LAYER {
                if sublevel_loses(cell(base_layer + d, offset)) {
                    layer_lost += 1;
                } else {
                    layer_recovered += 1;
                }
            }
            assert_eq!(layer_lost + layer_recovered, LAYER);
            assert!(layer_lost == 8 || layer_lost == 9);
            assert!(layer_recovered == 16 || layer_recovered == 17);
            total_lost += layer_lost;
            total_recovered += layer_recovered;
        }
        assert_eq!(total_lost, LAYER);
        assert_eq!(total_recovered, LAYER * 2);
        assert_eq!(total_lost + total_recovered, LAYER * 3);
    }
}

#[test]
fn determinism_and_cell_within_layer_invariance() {
    let base = 1600;
    for depth in [0, VENT_FROM, DRAIN_FROM, DRAIN_FROM + 15] {
        for s in all_services() {
            let first = cell(depth, 0);
            let expected_lack = lacking(first, s);
            let expected_ms = interval_ms(base, first, s);
            for offset in 0..LAYER {
                let idx = cell(depth, offset);
                assert_eq!(lacking(idx, s), expected_lack);
                assert_eq!(interval_ms(base, idx, s), expected_ms);
            }
            for offset in (0..LAYER).rev() {
                let idx = cell(depth, offset);
                assert_eq!(lacking(idx, s), expected_lack);
                assert_eq!(interval_ms(base, idx, s), expected_ms);
            }
        }
    }
}
