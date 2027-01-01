//! Cross-module wiring tests for carry, pack/unpack, snapshot, save/load, and boundaries.
mod common;
use common::{at, registry, world, BOX, STONE};
use mw_save::paged::{write_paged, PageLedger};
use mw_save::{SaveError, Writer};
use mw_space_store::{CarryError, SaveLedger, Space, SpaceKey, Spaces, Wrap, DOMAIN, LIMIT};
use mw_world::{coord, BlockAccess, BlockPos, BlockRegistry, Coord, AIR};

fn write_raw(disk: &mut common::Memory, root: &[u8], pages: &[(u64, u64)], payload: &[u8]) {
    let mut ledger = PageLedger::default();
    let mut encode = |_: u64| payload.to_vec();
    write_paged(disk, DOMAIN, root, pages, &mut ledger, &mut encode).unwrap();
}

#[test]
fn lift_save_reload_split_and_land_round_trip() {
    let reg_a = registry(&["t:stone", "t:box"]);
    let reg_b = registry(&["t:other", "t:box", "t:stone"]);
    let mut w = world();
    let origin = at(2, 3, 4);
    let cells = [at(2, 3, 4), at(3, 3, 4), at(2, 4, 4)];
    w.set_block(cells[0], STONE);
    w.set_block(cells[1], STONE);
    w.set_block(cells[2], BOX);
    w.set_cut(cells[2], 0b110);
    w.drain_events();

    let (mut spaces, mut disk, mut ledger) = (
        Spaces::new(),
        common::Memory::default(),
        SaveLedger::default(),
    );
    let (key, lifted) = spaces.lift(&mut w, &cells, origin).unwrap();
    assert_eq!(lifted.len(), 3);
    assert_eq!(spaces.get(key).unwrap().cut_faces(at(0, 1, 0)), 0b110);
    spaces.get_mut(key).unwrap().set_note(vec![4, 5, 6]);
    assert_eq!(spaces.save(&mut disk, &mut ledger, &reg_a).unwrap(), 1);

    // Reload with reordered registry, split one cell off, then save/reload again.
    let (mut loaded, mut ledger, missing) = Spaces::load(&mut disk, &reg_b).unwrap();
    assert!(missing.is_empty());
    assert_eq!(loaded.next_key(), key.0 + 1);
    assert_eq!(loaded.get(key).unwrap().note(), [4, 5, 6]);
    let box_b = reg_b.lookup("t:box").unwrap();
    assert_eq!(loaded.get(key).unwrap().get(at(0, 1, 0)), box_b);

    let (piece, moved) = loaded.split(key, &[at(0, 1, 0)]).unwrap();
    assert_eq!(moved.len(), 1);
    assert_eq!(loaded.get(piece).unwrap().get(at(0, 1, 0)), box_b);
    assert_eq!(loaded.get(key).unwrap().cells().len(), 2);
    assert_eq!(loaded.save(&mut disk, &mut ledger, &reg_b).unwrap(), 2);

    let (mut final_spaces, _, _) = Spaces::load(&mut disk, &reg_b).unwrap();
    let mut dst = world();
    let (_, landed_a) = final_spaces
        .land(&mut dst, key, origin, |b| b == AIR)
        .unwrap();
    let (_, landed_b) = final_spaces
        .land(&mut dst, piece, origin, |b| b == AIR)
        .unwrap();
    assert_eq!((landed_a.len(), landed_b.len()), (2, 1));
    assert_eq!(dst.block_or_air(cells[0]), reg_b.lookup("t:stone").unwrap());
    assert_eq!(dst.block_or_air(cells[1]), reg_b.lookup("t:stone").unwrap());
    assert_eq!(dst.block_or_air(cells[2]), box_b);
    assert!(final_spaces.is_removed(key) && final_spaces.is_removed(piece));
}

#[test]
fn looped_pack_unpack_put_save_and_snapshot_diff() {
    let reg_a = registry(&["t:stone", "t:box"]);
    let reg_b = registry(&["t:box", "t:stone"]);
    let wrap = Wrap::new(64, 32).unwrap();
    let mut space = Space::looped(wrap);
    let snap0 = space.snapshot();
    assert!(snap0.same(&space.snapshot()));

    assert_eq!(space.set(at(5, 0, 5), AIR), Some(AIR));
    assert!(
        space.is_empty(),
        "setting air on empty chunk must stay empty"
    );
    assert!(snap0.same(&space.snapshot()));

    space.set(at(-1, 2, 32), STONE).unwrap();
    space.set(at(0, 2, 0), BOX).unwrap();
    let snap1 = space.snapshot();
    assert!(!snap0.same(&snap1));
    let mut diff = snap0.changed(&snap1);
    diff.sort();
    assert_eq!(diff, [at(0, 2, 0), at(63, 2, 0)]);

    // Toggle a cell and revert: pointer differs (same() == false) while changed() is empty.
    space.set(at(0, 2, 0), STONE).unwrap();
    space.set(at(0, 2, 0), BOX).unwrap();
    let snap2 = space.snapshot();
    assert!(!snap1.same(&snap2));
    assert!(snap1.changed(&snap2).is_empty());

    let packed = space.pack(&reg_a);
    let (unpacked, missing) = Space::unpack(&packed, &reg_b).unwrap();
    assert!(missing.is_empty());
    assert_eq!(unpacked.wrap(), Some(wrap));
    assert_eq!(unpacked.get(at(63, 2, 0)), reg_b.lookup("t:stone").unwrap());
    assert_eq!(unpacked.get(at(0, 2, 0)), reg_b.lookup("t:box").unwrap());

    let mut spaces = Spaces::new();
    let explicit = SpaceKey(7);
    spaces.put(explicit, unpacked);
    assert_eq!(spaces.next_key(), 8);
    assert!(!spaces.is_removed(explicit));
    assert!(spaces.is_removed(SpaceKey(3)));

    // Known gap: Space::unpack calls decode_page without marking pages touched,
    // so saving an untouched unpacked space currently encodes 0 pages.
    let (mut disk, mut ledger) = (common::Memory::default(), SaveLedger::default());
    assert_eq!(spaces.save(&mut disk, &mut ledger, &reg_b).unwrap(), 0);

    let expected_pack = space.pack(&reg_b);
    spaces.put(explicit, space);
    assert_eq!(spaces.save(&mut disk, &mut ledger, &reg_b).unwrap(), 1);
    let (reloaded, _, _) = Spaces::load(&mut disk, &reg_b).unwrap();
    let back = reloaded.get(explicit).unwrap();
    assert_eq!(back.wrap(), Some(wrap));
    assert_eq!(back.pack(&reg_b), expected_pack);
}

#[test]
fn restore_replaces_existing_and_survives_save() {
    let reg = registry(&["t:stone", "t:box"]);
    let mut spaces = Spaces::new();
    let k = spaces.create(Wrap::new(64, 64));
    spaces.get_mut(k).unwrap().set(at(1, 0, 0), STONE);
    spaces.restore(SpaceKey(5), &[(at(3, 4, 5), BOX)], vec![9, 8]);
    assert_eq!(spaces.next_key(), 6);
    spaces.restore(k, &[(at(2, 0, 0), BOX)], vec![7]);
    assert_eq!(spaces.get(k).unwrap().wrap(), None);
    assert_eq!(spaces.get(k).unwrap().get(at(1, 0, 0)), AIR);
    assert_eq!(spaces.get(k).unwrap().get(at(2, 0, 0)), BOX);
    assert_eq!(spaces.get(k).unwrap().note(), [7]);

    let (mut disk, mut ledger) = (common::Memory::default(), SaveLedger::default());
    spaces.save(&mut disk, &mut ledger, &reg).unwrap();
    let (loaded, _, _) = Spaces::load(&mut disk, &reg).unwrap();
    assert_eq!(loaded.get(k).unwrap().get(at(2, 0, 0)), BOX);
    assert_eq!(loaded.get(SpaceKey(5)).unwrap().note(), [9, 8]);
}

#[test]
fn carry_errors_and_64bit_coord_overflow() {
    let mut w = world();
    let mut spaces = Spaces::new();
    let missing = SpaceKey(42);
    assert_eq!(
        spaces.land(&mut w, missing, at(0, 0, 0), |_| true).err(),
        Some(CarryError::NoSpace)
    );
    assert_eq!(
        spaces.split(missing, &[at(0, 0, 0)]).err(),
        Some(CarryError::NoSpace)
    );

    let ring = spaces.create(Wrap::new(64, 64));
    assert_eq!(
        spaces.split(ring, &[at(0, 0, 0)]).err(),
        Some(CarryError::Wrapped)
    );

    let straight = spaces.create(None);
    spaces.get_mut(straight).unwrap().set(at(1, 0, 0), STONE);
    assert_eq!(
        spaces.split(straight, &[at(9, 9, 9)]).err(),
        Some(CarryError::Nothing)
    );

    // Non-air target marked free by caller but denied by world edit check.
    w.set_block(at(1, 0, 0), BOX);
    w.set_edit_check(|p| p != at(1, 0, 0));
    w.drain_events();
    assert_eq!(
        spaces.land(&mut w, straight, at(0, 0, 0), |_| true).err(),
        Some(CarryError::Refused(at(1, 0, 0)))
    );
    assert!(spaces.get(straight).is_some());
    assert!(w.drain_events().is_empty());

    // Target chunk not loaded.
    assert_eq!(
        spaces.land(&mut w, straight, at(500, 0, 0), |_| true).err(),
        Some(CarryError::Unloaded(at(501, 0, 0)))
    );

    // 64-bit Coord overflow when shifting cell into world.
    let overflow_origin = BlockPos::new(Coord::MAX, coord(0), coord(0));
    assert_eq!(
        spaces
            .land(&mut w, straight, overflow_origin, |_| true)
            .err(),
        Some(CarryError::OutOfRange(at(1, 0, 0)))
    );
    assert_eq!(spaces.get(straight).unwrap().cells().len(), 1);
}

#[test]
fn limit_boundaries_and_determinism_across_insertion_order() {
    let reg = registry(&["t:stone", "t:box"]);
    let mut s = Space::default();
    assert_eq!(s.set(at(LIMIT, 0, 0), STONE), None);
    assert_eq!(s.set(at(-LIMIT - 1, 0, 0), STONE), None);
    assert!(s.is_empty());
    assert!(s.take_changes().is_empty());
    assert_eq!(s.set(at(LIMIT - 1, -LIMIT, 0), STONE), Some(AIR));
    assert_eq!(s.cells().len(), 1);

    let items = [
        (at(-5, 0, 3), STONE),
        (at(100, -2, 65), BOX),
        (at(0, 1, -70), STONE),
        (at(17, 17, 17), BOX),
    ];
    let (mut fwd, mut rev) = (Space::default(), Space::default());
    for &(p, b) in &items {
        fwd.set(p, b).unwrap();
    }
    for &(p, b) in items.iter().rev() {
        rev.set(p, b).unwrap();
    }
    assert_eq!(fwd.cells(), rev.cells());
    assert_eq!(fwd.pack(&reg), rev.pack(&reg));
}

#[test]
fn corrupt_root_pages_and_pack_payloads_are_rejected() {
    let reg = registry(&["t:stone"]);
    let mut disk = common::Memory::default();
    let corrupt_load = |disk: &mut common::Memory, root: &[u8], pages: &[(u64, u64)]| {
        write_raw(disk, root, pages, &[]);
        assert!(matches!(
            Spaces::load(disk, &reg),
            Err(SaveError::Corrupt(_))
        ));
    };
    let corrupt_pack = |payload: &[u8]| {
        let mut w = Writer::new();
        w.i32(0).i32(0).u32(1).i32(0).i32(0).i32(0).bytes(payload);
        assert!(matches!(
            Space::unpack(&w.finish(), &reg),
            Err(SaveError::Corrupt(_))
        ));
    };

    let root = |fmt: u32, next: u32, entries: &[(u32, i32, i32)], extra: &[u8]| {
        let mut w = Writer::new();
        w.u32(fmt).u32(next).u64(0).u32(entries.len() as u32);
        for &(k, x, z) in entries {
            w.u32(k).i32(x).i32(z).bytes(&[]);
        }
        [w.finish(), extra.to_vec()].concat()
    };

    write_raw(&mut disk, &root(99, 0, &[], &[]), &[], &[]);
    assert!(matches!(
        Spaces::load(&mut disk, &reg),
        Err(SaveError::Version(99))
    ));
    corrupt_load(&mut disk, &root(1, 1, &[(5, 0, 0)], &[]), &[]);
    corrupt_load(&mut disk, &root(1, 2, &[(0, 0, 0), (0, 0, 0)], &[]), &[]);
    corrupt_load(&mut disk, &root(1, 1, &[(0, 15, 16)], &[]), &[]);
    corrupt_load(&mut disk, &root(1, 0, &[], &[1, 2, 3, 4]), &[]);
    corrupt_load(&mut disk, &root(1, 1, &[], &[]), &[(1u64 << 30, 1)]);

    for [x, z] in [[0, 16], [15, 16], [LIMIT + 16, 16]] {
        let mut w = Writer::new();
        w.i32(x).i32(z).u32(0);
        assert!(matches!(
            Space::unpack(&w.finish(), &reg),
            Err(SaveError::Corrupt(_))
        ));
    }

    let mut bad_names = Writer::new();
    bad_names.u32(1000);
    corrupt_pack(&bad_names.finish());
    let mut bad_chunks = Writer::new();
    bad_chunks.u32(1).str("").u32(1000);
    corrupt_pack(&bad_chunks.finish());
}
