//! 从 `region_bg_delta` 拆出：`manifest_v4_validates_deltas_and_dual_reads_legacy_v2`、`dirstore_sync_delta_write_amplification_and_compaction`。

use super::*;

#[test]
fn manifest_v4_validates_deltas_and_dual_reads_legacy_v2() {
    use mw_save::fnv1a_32;
    use mw_save::generation::{is_managed, FaultIo, GenStore, Manifest, SaveIo};

    assert!(is_managed("r.0.0.0.3.mwd"));
    assert!(is_managed("r.base-nether.-1.0.2.5.mwd"));
    assert!(!is_managed("r.0.0.0.mwd"));

    let meta = b"seed 1\n";
    let r1 = b"region1!";
    let body = format!(
        "mw-save-manifest 2\ngen 1\nprev none\ntime_ms 0\n\
         meta world.1.txt {} {:08x}\n\
         region 0 0 0 r.0.0.0.1.mwr {} {:08x}\n",
        meta.len(),
        fnv1a_32(meta),
        r1.len(),
        fnv1a_32(r1),
    );
    let legacy = format!("{body}checksum {:08x}\n", fnv1a_32(body.as_bytes()));
    let mut io = FaultIo::new();
    io.write_file("world.1.txt", meta).unwrap();
    io.write_file("r.0.0.0.1.mwr", r1).unwrap();
    io.write_file("save.1.manifest", legacy.as_bytes()).unwrap();
    let mut s = GenStore::open(io).unwrap();
    let mut tx = s.begin_commit();
    tx.put_region_delta([0, 0, 0], vec![7; 12]);
    assert_eq!(tx.commit(10).unwrap(), 2);
    let m = s.manifest().unwrap().clone();
    assert_eq!(m.region_deltas[&[0, 0, 0]].len(), 1);
    let text = m.to_text();
    assert!(text.starts_with("mw-save-manifest 4\n"));
    assert_eq!(Manifest::from_text(&text).unwrap(), m);

    let mut flipped = text.into_bytes();
    let end = flipped.len() - 2;
    flipped[end] = if flipped[end] == b'0' { b'1' } else { b'0' };
    assert!(Manifest::from_text(std::str::from_utf8(&flipped).unwrap()).is_err());

    let mut orphan = m.clone();
    orphan.regions.clear();
    assert!(Manifest::from_text(&orphan.to_text()).is_err());
}

#[test]
fn dirstore_sync_delta_write_amplification_and_compaction() {
    let d = temp_dir("sync-delta");
    let r = reg();
    let mut s = DirStore::create(&d, &r, WorldMeta::default()).unwrap();
    for i in 0..512usize {
        s.put(
            ChunkPos::new(
                coord((i % 8) as i32),
                coord(((i / 8) % 8) as i32),
                coord((i / 64) as i32),
            ),
            &make_chunk(i),
        );
    }
    s.flush().unwrap();
    let base_bytes = inspect(&d).unwrap().parts["地形"].bytes;
    let (mut saw_delta, mut saw_compact) = (false, false);
    for round in 0..(COMPACT_APPENDS + 2) {
        let mut c = make_chunk(0);
        c.set(
            LocalPos::from_index(round as usize),
            BlockId(if round % 2 == 0 { 1 } else { 2 }),
        );
        s.put(ChunkPos::new(0, 0, 0), &c);
        s.flush().unwrap();
        let written = inspect(&d).unwrap().parts["地形"].written;
        if written * 20 < base_bytes {
            saw_delta = true;
        }
        if saw_delta && written >= base_bytes / 2 {
            saw_compact = true;
        }
    }
    assert!(saw_delta && saw_compact);
    drop(s);
    let mut reopened = DirStore::open(&d, &r).unwrap();
    let c0 = reopened.get(ChunkPos::new(0, 0, 0)).unwrap().unwrap();
    let last = COMPACT_APPENDS + 1;
    assert_eq!(
        c0.get(LocalPos::from_index(last as usize)),
        BlockId(if last % 2 == 0 { 1 } else { 2 })
    );
    assert_eq!(
        reopened.get(ChunkPos::new(7, 7, 7)).unwrap().unwrap(),
        make_chunk(511)
    );
    let _ = std::fs::remove_dir_all(&d);
}
