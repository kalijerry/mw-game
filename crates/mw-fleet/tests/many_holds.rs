//! 交错隔墙把船分成大量单格舱，进水和破损不能在存档时被截掉。
mod common;
use common::{fleet, Shelf, Yard};
use mw_fleet::{decode_note, Heading, SpaceKey, Spaces};
use mw_world::{BlockPos, Coord, AIR};

fn cabins(width: Coord, length: Coord) -> (Yard, SpaceKey) {
    let mut y = Yard::new();
    let planks = y.id("base:planks");
    let core = BlockPos::new(-width / 2, 12, -length / 2);
    for x in 0..width {
        for z in 0..length {
            for h in 0..3 {
                if h != 1 || x % 2 == 0 || z % 2 == 0 {
                    y.world
                        .set_block(BlockPos::new(core.x + x, core.y + h, core.z + z), planks)
                        .unwrap();
                }
            }
        }
    }
    y.world.set_block(core, y.id("base:vehicle_core")).unwrap();
    let k = y.launch(core, Heading::North).unwrap();
    (y, k)
}

#[test]
fn keeps_all_volume_entries_above_four_thousand() {
    let (mut y, k) = cabins(129, 131);
    y.fleet.write_notes(&mut y.spaces);
    let note = decode_note(y.spaces.get(k).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(note.hydro().unwrap().unwrap().hold_volumes.len(), 64 * 65);
    let mut bad = note.extensions;
    let tag = b"mw:hydro\0";
    let start = bad.windows(tag.len()).position(|w| w == tag).unwrap() + tag.len() + 4;
    bad[start + 25..start + 29].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(mw_fleet::extract_hydro(&bad).is_err());
}

#[test]
fn breached_single_cell_holds_survive_save_and_thaw() {
    let (mut y, k) = cabins(67, 65);
    // 各舱只拆底面，剩下五面仍能容水。每舱都应独立记住一个空格。
    for x in (1..66).step_by(2) {
        for z in (1..64).step_by(2) {
            let p = BlockPos::new(x, 0, z);
            y.spaces.get_mut(k).unwrap().set(p, AIR).unwrap();
            let out = y.fleet.edited(&mut y.spaces, &y.catalog, k, p).unwrap();
            assert!(out.split.is_empty() && out.lost.is_empty());
        }
    }
    y.fleet.write_notes_at(&mut y.spaces, y.ms, "base:main");
    let bytes = y.spaces.get(k).unwrap().note();
    let before = decode_note(bytes).unwrap().unwrap().memory.breached;
    assert_eq!(before.len(), 33 * 32);
    assert!(before.iter().all(|h| h.cells.len() == 1));
    let tag = b"mw:state\0";
    let start = bytes.windows(tag.len()).position(|w| w == tag).unwrap() + tag.len() + 4;
    // 破损舱个数、第一舱格数、最后一舱格数均须按剩余字节校验。
    for offset in [5, 13, 13 + 20 * (before.len() - 1)] {
        let mut bad = bytes.to_vec();
        bad[start + offset..start + offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_note(&bad).is_err());
    }
    let mut store = Shelf::default();
    y.spaces
        .save(&mut store, &mut Default::default(), &y.registry)
        .unwrap();
    let (mut spaces, _, missing) = Spaces::load(&mut store, &y.registry).unwrap();
    assert!(missing.is_empty());
    let mut back = fleet();
    assert!(back.restore_in(&spaces, &y.catalog, "base:main").is_empty());
    back.step(&y.world, &mut spaces, &y.catalog, y.ms + 10);
    assert!(back.status(k).is_some());
    back.write_notes(&mut spaces);
    let after = decode_note(spaces.get(k).unwrap().note())
        .unwrap()
        .unwrap()
        .memory
        .breached;
    assert_eq!(after, before);
}
