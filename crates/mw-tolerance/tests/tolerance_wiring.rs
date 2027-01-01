//! Cross-module wiring tests for `mw_tolerance` layout overhead rules.

use mw_tolerance::{overhead_ms, Layout, CARRY_MS, SETUP_MS, SHAKE_MS};

const ALL_BOOLS: [bool; 2] = [false, true];

fn all_layouts() -> Vec<Layout> {
    let mut layouts = Vec::with_capacity(8);
    for feeds_next in ALL_BOOLS {
        for grouped in ALL_BOOLS {
            for shaken in ALL_BOOLS {
                layouts.push(Layout {
                    feeds_next,
                    grouped,
                    shaken,
                });
            }
        }
    }
    layouts
}

fn expected_overhead(layout: Layout, changeover: bool) -> u64 {
    let mut total = 0u64;
    if !layout.feeds_next {
        total += CARRY_MS;
    }
    if changeover {
        total += if layout.grouped {
            SETUP_MS / 2
        } else {
            SETUP_MS
        };
    }
    if layout.shaken {
        total += SHAKE_MS;
    }
    total
}

#[test]
fn default_layout_starts_unfed_ungrouped_and_unshaken() {
    let default = Layout::default();
    assert!(!default.feeds_next);
    assert!(!default.grouped);
    assert!(!default.shaken);
    assert_eq!(overhead_ms(default, false), CARRY_MS);
    assert_eq!(overhead_ms(default, true), CARRY_MS + SETUP_MS);
}

#[test]
fn constants_are_positive_even_setup_and_non_overflowing() {
    assert_eq!(CARRY_MS, 2_000);
    assert_eq!(SETUP_MS, 8_000);
    assert_eq!(SHAKE_MS, 4_000);
    assert_eq!(SETUP_MS % 2, 0);
    let max_sum = CARRY_MS
        .checked_add(SETUP_MS)
        .and_then(|v| v.checked_add(SHAKE_MS));
    assert_eq!(max_sum, Some(14_000));
}

#[test]
fn exhaustive_state_table_matches_independent_sum() {
    let layouts = all_layouts();
    assert_eq!(layouts.len(), 8);
    for layout in layouts {
        for changeover in ALL_BOOLS {
            assert_eq!(
                overhead_ms(layout, changeover),
                expected_overhead(layout, changeover),
                "mismatch for {layout:?}, changeover={changeover}"
            );
        }
    }
}

#[test]
fn bounds_match_expected_minimizers_and_maximizer() {
    let min_expected = 0;
    let max_expected = CARRY_MS + SETUP_MS + SHAKE_MS;
    let mut mins = Vec::new();
    let mut maxs = Vec::new();

    for layout in all_layouts() {
        for changeover in ALL_BOOLS {
            let value = overhead_ms(layout, changeover);
            assert!(value >= min_expected);
            assert!(value <= max_expected);
            if value == min_expected {
                mins.push((layout, changeover));
            }
            if value == max_expected {
                maxs.push((layout, changeover));
            }
        }
    }

    assert_eq!(
        mins,
        vec![
            (
                Layout {
                    feeds_next: true,
                    grouped: false,
                    shaken: false,
                },
                false,
            ),
            (
                Layout {
                    feeds_next: true,
                    grouped: true,
                    shaken: false,
                },
                false,
            )
        ]
    );
    assert_eq!(
        maxs,
        vec![(
            Layout {
                feeds_next: false,
                grouped: false,
                shaken: true,
            },
            true,
        )]
    );
}

#[test]
fn single_flag_deltas_are_additive_and_order_independent() {
    for grouped in ALL_BOOLS {
        for shaken in ALL_BOOLS {
            for changeover in ALL_BOOLS {
                let unfed = Layout {
                    feeds_next: false,
                    grouped,
                    shaken,
                };
                let fed = Layout {
                    feeds_next: true,
                    ..unfed
                };
                assert_eq!(
                    overhead_ms(unfed, changeover) - overhead_ms(fed, changeover),
                    CARRY_MS
                );
            }
        }
    }

    for feeds_next in ALL_BOOLS {
        for grouped in ALL_BOOLS {
            for changeover in ALL_BOOLS {
                let calm = Layout {
                    feeds_next,
                    grouped,
                    shaken: false,
                };
                let shaken = Layout {
                    shaken: true,
                    ..calm
                };
                assert_eq!(
                    overhead_ms(shaken, changeover) - overhead_ms(calm, changeover),
                    SHAKE_MS
                );
            }
        }
    }

    for feeds_next in ALL_BOOLS {
        for shaken in ALL_BOOLS {
            let ungrouped = Layout {
                feeds_next,
                grouped: false,
                shaken,
            };
            let grouped = Layout {
                grouped: true,
                ..ungrouped
            };
            assert_eq!(overhead_ms(ungrouped, false), overhead_ms(grouped, false));
            assert_eq!(
                overhead_ms(ungrouped, true) - overhead_ms(grouped, true),
                SETUP_MS / 2
            );
            assert_eq!(
                overhead_ms(ungrouped, true) - overhead_ms(ungrouped, false),
                SETUP_MS
            );
            assert_eq!(
                overhead_ms(grouped, true) - overhead_ms(grouped, false),
                SETUP_MS / 2
            );
        }
    }
}

#[test]
fn repeated_and_reversed_calls_are_deterministic_and_copy_safe() {
    let mut forward = Vec::new();
    let layouts = all_layouts();
    for &layout in &layouts {
        let copied = layout;
        assert_eq!(copied, layout);
        assert!(!format!("{layout:?}").is_empty());
        for changeover in ALL_BOOLS {
            forward.push(overhead_ms(copied, changeover));
        }
    }

    let mut reversed = Vec::new();
    for &layout in layouts.iter().rev() {
        for &changeover in ALL_BOOLS.iter().rev() {
            reversed.push(overhead_ms(layout, changeover));
        }
    }
    reversed.reverse();
    assert_eq!(forward, reversed);
}

#[test]
fn multi_batch_schedule_reaches_break_even_between_line_and_group() {
    let line = Layout {
        feeds_next: true,
        grouped: false,
        shaken: false,
    };
    let group = Layout {
        feeds_next: false,
        grouped: true,
        shaken: false,
    };

    // With 2 batches and 1 changeover: line = SETUP_MS (8000), group = 2*CARRY_MS + SETUP_MS/2 (8000).
    let schedule = [false, true];
    let line_total: u64 = schedule.iter().map(|&chg| overhead_ms(line, chg)).sum();
    let group_total: u64 = schedule.iter().map(|&chg| overhead_ms(group, chg)).sum();
    assert_eq!(line_total, group_total);
    assert_eq!(line_total, 8_000);

    // Adding shake adds SHAKE_MS per batch equally to both layouts.
    let shaken_line = Layout {
        shaken: true,
        ..line
    };
    let shaken_group = Layout {
        shaken: true,
        ..group
    };
    let shaken_line_total: u64 = schedule
        .iter()
        .map(|&chg| overhead_ms(shaken_line, chg))
        .sum();
    let shaken_group_total: u64 = schedule
        .iter()
        .map(|&chg| overhead_ms(shaken_group, chg))
        .sum();
    let batch_count = schedule.len() as u64;
    assert_eq!(shaken_line_total, line_total + batch_count * SHAKE_MS);
    assert_eq!(shaken_group_total, group_total + batch_count * SHAKE_MS);
}
