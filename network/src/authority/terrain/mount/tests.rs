//! 宿主挂载沿用逐格载荷的快照、修订和事件语义。
use super::*;
use mw_runtime::{ModuleSet, WorldConfig};

fn names() -> NameTable {
    let mut list = vec!["base:air".to_owned()];
    list.extend((1..=SLOTS).map(|n| format!("base:block_{n}")));
    NameTable::from_names(list)
}

fn old(pos: ChunkPos, chunk: &Chunk) -> Vec<u8> {
    let mut bytes = vec![1];
    mw_coord::put3(&mut bytes, [pos.x, pos.y, pos.z]);
    for (_, id) in chunk.iter() {
        bytes.extend(id.0.to_le_bytes());
    }
    bytes
}

#[test]
fn compact_and_wide_mounts_match_the_old_payload() {
    let world = || {
        let mut modules = ModuleSet::new();
        modules.add(TerrainModule::new(names(), BTreeMap::new()));
        modules.build(WorldConfig::default()).unwrap()
    };
    let (mut new, mut baseline) = (world(), world());
    let pos = ChunkPos::new(5_000_000_000, -5, -2);
    let air = Chunk::default();
    let solid = Chunk::filled(BlockId(2));
    let mut edited = solid.clone();
    edited.set(LocalPos::new(9, 1, 1), BlockId(1));
    let mut stale = edited.clone();
    stale.set(LocalPos::new(9, 1, 1), BlockId(0));
    let mixed = |n| {
        let ids: Vec<_> = (0..CHUNK_VOLUME).map(|i| BlockId((i % n) as u32)).collect();
        Chunk::from_cells(&ids)
    };
    for (i, (chunk, tag)) in [
        (air, COMPACT),
        (solid, COMPACT),
        (edited, COMPACT),
        (stale, 1),
        (mixed(SLOTS), COMPACT),
        (mixed(SLOTS + 1), 1),
    ]
    .into_iter()
    .enumerate()
    {
        let payload = encode(pos, Some(&chunk));
        assert_eq!(payload[0], tag);
        let drop = encode(pos, None);
        if i < 2 {
            assert_eq!(payload.len(), drop.len() + 5);
        }
        let before = 2 * i as u64;
        baseline
            .install_host_result(TERRAIN_ID, old(pos, &chunk))
            .unwrap();
        new.install_host_result(TERRAIN_ID, payload.clone())
            .unwrap();
        assert!(new.install_host_result(TERRAIN_ID, payload).is_err());
        let snapshot = new.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
        assert_eq!(snapshot.0, before + 1);
        assert_eq!(
            snapshot,
            baseline.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap()
        );
        assert_eq!(
            snapshot.1.log.since(before).unwrap().next(),
            Some(TerrainEvent::Mounted(pos))
        );

        for w in [&mut new, &mut baseline] {
            w.install_host_result(TERRAIN_ID, drop.clone()).unwrap();
            let (rev, snap) = w.snapshot_of::<TerrainSnapshot>(TERRAIN_ID).unwrap();
            assert_eq!(rev, before + 2);
            assert!(snap.chunks.is_empty());
            assert_eq!(snap.log.end(), rev);
            assert_eq!(
                snap.log.since(rev - 1).unwrap().next(),
                Some(TerrainEvent::Dropped(pos))
            );
        }
    }
}

#[test]
fn malformed_and_player_mounts_leave_the_terrain_untouched() {
    let mut sys = TerrainSystem {
        names: names(),
        chunks: BTreeMap::new(),
        placements: 0,
        snapshot_dirty: BTreeSet::new(),
        fresh: Vec::new(),
    };
    let pos = ChunkPos::new(0, 0, 0);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    let compact = encode(pos, Some(&chunk));
    let mut reject = |bytes: &[u8]| assert!(sys.command_as(0, 0, bytes).is_err());
    let mut out_of_range = compact.clone();
    *out_of_range.last_mut().unwrap() = 2;
    reject(&out_of_range);
    let mut unused = compact.clone();
    let start = unused.len() - CHUNK_VOLUME;
    unused[start..].fill(0);
    reject(&unused);
    let mut duplicate = compact.clone();
    duplicate[start - 4..start].fill(0);
    reject(&duplicate);
    let unknown = Chunk::filled(BlockId(u32::MAX));
    reject(&encode(pos, Some(&unknown)));
    reject(&old(pos, &unknown));
    reject(&[COMPACT, 0, 0, 0, u8::MAX]);
    for mut bytes in [compact, old(pos, &chunk), encode(pos, None)] {
        assert!(sys.preflight_command(1, 0, &bytes).is_err());
        assert!(sys.command_as(1, 0, &bytes).is_err());
        assert!(sys.command_as(0, 0, &bytes[..bytes.len() - 1]).is_err());
        bytes.push(0);
        assert!(sys.command_as(0, 0, &bytes).is_err());
    }
    assert!(sys.chunks.is_empty());
    assert!(sys.snapshot_dirty.is_empty());
    assert!(sys.fresh.is_empty());
}

#[test]
fn compact_decode_matches_ordered_writes_across_width_changes() {
    for n in [1, 2, 3, 4, 5, 16, 17, SLOTS - 1, SLOTS] {
        for has_air in [false, true] {
            // 逆序访问调色板，空气放在表尾。无空气时内部多一项。
            let mut body = vec![(n - 1) as u8];
            for i in 0..n {
                let id = n - i - usize::from(has_air);
                body.extend((id as u32).to_le_bytes());
            }
            let mut reference = Chunk::default();
            for i in 0..CHUNK_VOLUME {
                if n > 1 {
                    body.push((n - 1 - i % n) as u8);
                }
                let id = i % n + usize::from(!has_air);
                reference.set(LocalPos::from_index(i), BlockId(id as u32));
            }
            let mut actual = decode(COMPACT, &body, SLOTS + 1).unwrap();
            assert_eq!(actual, reference, "{n} {has_air}");
            assert_eq!(actual.condense(), reference.condense());
            assert_eq!(actual, reference);
            let p = LocalPos::from_index(CHUNK_VOLUME - 1);
            let next = BlockId((SLOTS + 1) as u32);
            assert_eq!(actual.set(p, next), reference.set(p, next));
            assert_eq!(actual, reference);
        }
    }
}
