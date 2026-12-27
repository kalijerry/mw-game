use mw_world::*;

fn lcg(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s >> 33
}

#[test]
fn coords_handle_negatives() {
    let p = BlockPos::new(-1, -16, 17);
    assert_eq!(p.chunk(), ChunkPos::new(-1, -1, 1));
    assert_eq!(p.local(), LocalPos::new(15, 0, 1));
    assert_eq!(p.chunk().origin().offset([15, 0, 1]), p);
    for i in [0, 1, 255, 4095] {
        assert_eq!(LocalPos::from_index(i).index(), i);
    }
}

#[test]
fn uniform_chunk_uses_no_data() {
    let c = Chunk::filled(BlockId(3));
    assert_eq!(c.heap_bytes(), 0);
    assert_eq!(c.get(LocalPos::new(5, 5, 5)), BlockId(3));
    assert!(Chunk::default().is_empty());
}

#[test]
fn matches_reference_across_palette_growth() {
    let mut c = Chunk::default();
    let mut reference = vec![AIR; CHUNK_VOLUME];
    let mut s = 7;
    for step in 0..20000 {
        let i = (lcg(&mut s) as usize) % CHUNK_VOLUME;
        // 方块种类随步数逐渐增多，覆盖 1、2、4、8、16 位宽。
        let kinds = 1 + (step / 80) as u64;
        let id = BlockId((lcg(&mut s) % kinds) as u32);
        let old = c.set(LocalPos::from_index(i), id);
        assert_eq!(old, reference[i]);
        reference[i] = id;
    }
    for (i, &want) in reference.iter().enumerate() {
        assert_eq!(c.get(LocalPos::from_index(i)), want);
    }
    let non_air = reference.iter().filter(|&&b| b != AIR).count();
    assert_eq!(c.non_air(), non_air);
    c.compact();
    for (i, &want) in reference.iter().enumerate() {
        assert_eq!(c.get(LocalPos::from_index(i)), want);
    }
}

#[test]
fn compact_returns_to_uniform() {
    let mut c = Chunk::default();
    let p = LocalPos::new(1, 2, 3);
    c.set(p, BlockId(9));
    let rev = c.revision();
    c.set(p, BlockId(9));
    assert_eq!(c.revision(), rev);
    c.set(p, AIR);
    c.compact();
    assert_eq!(c.heap_bytes(), 0);
    assert!(c.is_empty());
}

#[test]
fn full_replacement_compacts_to_the_last_live_id() {
    let rock = BlockId(70_000);
    let mut c = Chunk::from_cells(&[rock; CHUNK_VOLUME]);
    assert_eq!(c.palette(), &[AIR, rock]);
    assert_eq!(c.revision(), CHUNK_VOLUME as u64);
    assert_eq!(c.present().collect::<Vec<_>>(), [rock]);
    let before = c.clone();
    c.compact();
    assert_eq!(c.uniform(), Some(rock));
    assert_eq!(c.palette(), &[rock]);
    assert_eq!(c.non_air(), CHUNK_VOLUME);
    assert_eq!(c.revision(), before.revision());
    before.differences(&c, |_, _, _| panic!("压紧改变了方块"));

    let p = LocalPos::from_index(CHUNK_VOLUME - 1);
    let mut edited = c.clone();
    assert_eq!(edited.set(p, AIR), rock);
    assert!(edited.condense());
    let shared = edited.clone();
    assert_eq!(edited.set(p, rock), AIR);
    edited.compact();
    assert_eq!(edited.uniform(), Some(rock));
    assert_eq!(edited.revision(), c.revision() + 2);
    assert_eq!(shared.non_air(), CHUNK_VOLUME - 1);
    assert!(shared.is_condensed());
    let mut changes = Vec::new();
    c.differences(&shared, |i, was, now| changes.push((i, was, now)));
    assert_eq!(changes, [(CHUNK_VOLUME - 1, rock, AIR)]);

    c.remap_blocks(|_| AIR);
    assert_eq!(c.uniform(), Some(AIR));
    assert_eq!(c.non_air(), 0);
    assert_eq!(c.revision(), before.revision());
    assert!(c.iter().all(|(_, id)| id == AIR));
}

#[test]
fn sparse_locations_match_the_full_scan_after_repacking() {
    let marker = BlockId(777);
    let mut chunk = Chunk::filled(BlockId(1));
    assert_eq!(chunk.locations_of(BlockId(1)).len(), CHUNK_VOLUME);
    let positions = [0, 17, CHUNK_VOLUME - 1].map(LocalPos::from_index);
    for p in positions {
        chunk.set(p, marker);
    }
    for n in 2..=280 {
        chunk.set(LocalPos::from_index(256 + n), BlockId(n as u32));
        if [2, 4, 16, 256, 280].contains(&n) {
            assert_eq!(chunk.locations_of(marker), positions);
            chunk.condense();
            assert_eq!(chunk.locations_of(marker), positions);
        }
    }
    for p in positions {
        chunk.set(p, AIR);
    }
    assert!(chunk.locations_of(marker).is_empty());
    assert_eq!(chunk.locations_of(AIR), positions);
}
