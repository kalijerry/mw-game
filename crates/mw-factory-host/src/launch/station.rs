//! 轨道站任务追加到旧型号之后。每趟一批，返回件从转运坞取。

use super::rockets::{collector, Row};
use mw_mod_launch::Cargo;

pub(super) const MISSIONS: &[(Cargo, Row)] = &[
    (
        Cargo::Hub,
        collector("orb_hub_ship", 32, 240_000, &[("orb_datum", 1)], None),
    ),
    (
        Cargo::Grid,
        collector("orb_grid_ship", 32, 240_000, &[("orb_voltage", 1)], None),
    ),
    (
        Cargo::Air,
        collector("orb_air_ship", 32, 240_000, &[("orb_pressure", 1)], None),
    ),
    (
        Cargo::Lab,
        collector("orb_lab_ship", 32, 240_000, &[("orb_blank", 1)], None),
    ),
    (
        Cargo::Batteries,
        collector("orb_power_ship", 6, 120_000, &[], None),
    ),
    (
        Cargo::Water,
        collector("orb_ice_ship", 6, 120_000, &[], None),
    ),
    (
        Cargo::Process,
        collector("orb_crystal_ship", 6, 180_000, &[("orb_crystal", 4)], None),
    ),
    (
        Cargo::Process,
        collector("orb_fiber_ship", 6, 150_000, &[("orb_fiber", 8)], None),
    ),
    (
        Cargo::Process,
        collector("orb_alloy_ship", 6, 210_000, &[("orb_alloy", 2)], None),
    ),
];
