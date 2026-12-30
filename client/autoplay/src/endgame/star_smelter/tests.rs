use super::*;
use std::collections::BTreeSet;

fn star_forge_part_offsets(key: &str) -> Vec<[i32; 3]> {
    let raw = include_str!("../../../../../crates/mw-structure/data/star_forge.txt");
    let mut cur = "";
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix("= ") {
            cur = name;
            continue;
        }
        if cur != key || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        let x1: i32 = cols[0].parse().unwrap();
        let y1: i32 = cols[1].parse().unwrap();
        let z1: i32 = cols[2].parse().unwrap();
        let x2: i32 = cols[3].parse().unwrap();
        let y2: i32 = cols[4].parse().unwrap();
        let z2: i32 = cols[5].parse().unwrap();
        let mirrored = cols.get(6) == Some(&"m");
        for x in x1.min(x2)..=x1.max(x2) {
            for y in y1.min(y2)..=y1.max(y2) {
                for z in z1.min(z2)..=z1.max(z2) {
                    out.push([x, y, z]);
                    if mirrored && x != 0 {
                        out.push([-x, y, z]);
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out
}

#[test]
fn catalyst_layout_matches_blueprint_and_supports_every_cell_in_order() {
    let origin = BlockPos::new(-5_000_000_000_i64, 65, 8_000_000_000_i64);
    for coil_tier in [6_u8, 7_u8] {
        let layout = catalyst_forge_layout(origin, coil_tier);
        assert_eq!(layout.len(), 12);
        let unique: BTreeSet<_> = layout.iter().map(|(_, p)| *p).collect();
        assert_eq!(unique.len(), 12);

        let expected_coil = if coil_tier >= 7 {
            CATALYST_FORGE_COIL_T7
        } else {
            CATALYST_FORGE_COIL_T6
        };
        assert_eq!(
            layout.last(),
            Some(&(expected_coil, origin.offset([0, 1, 0])))
        );
        assert!(layout.contains(&(CATALYST_FORGE_CONTROLLER, origin)));
        assert!(layout.contains(&(CATALYST_FORGE_ENERGY_PORT_T6, origin.offset([0, -1, 0]))));
        assert!(layout.contains(&(CATALYST_FORGE_ITEM_IN, origin.offset([-1, 0, 0]))));
        assert!(layout.contains(&(CATALYST_FORGE_ITEM_OUT, origin.offset([1, 0, 0]))));
        assert!(layout.contains(&(CATALYST_FORGE_FLUID_IN, origin.offset([0, -1, 1]))));
        assert!(layout.contains(&(CATALYST_FORGE_RESIDUE_OUT, origin.offset([0, -1, -1]))));

        // 逐格校验支撑面：底面三格贴地（y == origin.y - 1），其余必须邻接已摆放格。
        let mut placed = BTreeSet::new();
        for &(key, pos) in &layout {
            if pos.y == origin.y - 1 {
                placed.insert(pos);
                continue;
            }
            let adj = [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ]
            .into_iter()
            .any(|d| placed.contains(&pos.offset(d)));
            assert!(adj, "{key} at {pos:?} lacks an already-placed support face");
            placed.insert(pos);
        }
    }
}

#[test]
fn star_forge_ports_match_blueprint_data_on_64bit_coords() {
    let origin = BlockPos::new(12_000_000_000_i64, 70, -15_000_000_000_i64);
    let ports = star_forge_smelt_ports(origin);
    let rel = |p: BlockPos| {
        [
            (p.x - origin.x) as i32,
            (p.y - origin.y) as i32,
            (p.z - origin.z) as i32,
        ]
    };

    assert_eq!(
        vec![rel(ports.fuel_port)],
        star_forge_part_offsets("@fuel_port")
    );
    assert_eq!(
        vec![rel(ports.item_in)],
        star_forge_part_offsets("@item_in")
    );
    assert_eq!(
        vec![rel(ports.hot_out)],
        star_forge_part_offsets("@hot_out")
    );
    let mut energy: Vec<_> = ports.energy_ports.into_iter().map(rel).collect();
    energy.sort_unstable();
    assert_eq!(energy, star_forge_part_offsets("@energy_port"));
    let mut bays: Vec<_> = ports.bays.into_iter().map(rel).collect();
    bays.sort_unstable();
    assert_eq!(bays, star_forge_part_offsets("@bay"));
}

#[test]
fn ways_register_both_catalyst_and_star_forge_stellar_alloy_routes() {
    let mut table = BTreeMap::new();
    ways(&mut table);

    let catalyst = &table[CATALYST_ALLOY_INGOT];
    assert_eq!(catalyst.len(), 2);
    assert_eq!(catalyst[0].out, 8);
    assert!(catalyst[0]
        .inputs
        .contains(&("catalyst_fluid_t6".into(), CATALYST_FLUID_ML)));
    assert_eq!(catalyst[1].out, 12);
    assert!(catalyst[1]
        .inputs
        .contains(&("dense_core_nickel".into(), 1)));

    let stellar = &table[STELLAR_ALLOY_INGOT];
    assert_eq!(stellar.len(), 2);
    assert_eq!(
        stellar[0].how,
        How::Machine(CATALYST_FORGE_CONTROLLER.into(), CATALYST_STELLAR_ID.into())
    );
    assert_eq!(stellar[0].out, 2);
    assert!(stellar[0]
        .inputs
        .contains(&("catalyst_fluid_t7".into(), CATALYST_FLUID_ML)));
    assert_eq!(
        stellar[1].how,
        How::Machine(STAR_FORGE_CONTROLLER.into(), STAR_FORGE_STELLAR_ID.into())
    );
    assert_eq!(stellar[1].out, 1);
    assert_eq!(
        stellar[1].inputs,
        vec![
            (CATALYST_ALLOY_INGOT.into(), 1),
            (super::super::STAR_CORE_FUEL.into(), 1),
        ]
    );
}

#[test]
fn star_forge_fuel_needed_matches_level_one_burn_math() {
    // 冷炉点火 100 份，1 批（10 秒，1 档）：10_000 * 1_000 / 6_000_000 = 1.67 -> 向上取整 2 份。
    assert_eq!(star_forge_fuel_needed(1, false), 102);
    assert_eq!(star_forge_fuel_needed(4, true), 2);
    // 5 锭需 2 波（20 秒）：20_000 * 1_000 / 6_000_000 = 3.33 -> 向上取整 4 份。
    assert_eq!(star_forge_fuel_needed(5, true), 4);
    assert_eq!(star_forge_fuel_needed(5, false), 104);
}
