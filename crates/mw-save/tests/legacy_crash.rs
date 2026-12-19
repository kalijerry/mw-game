//! `import_legacy_io` 逐 I/O 步崩溃注入测试（`FaultIo` + `Tear::Empty` / `Tear::Half`）。

use mw_save::generation::{import_legacy_io, FaultIo, GenStore, SaveIo, Tear};
use mw_save::{WorldMeta, GENERATIONAL_STUB};
use mw_world::ChunkPos;

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c9dc5u32, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x01000193)
    })
}

fn make_region(pos: ChunkPos, payload: &[u8]) -> Vec<u8> {
    let mut out = b"MWRG".to_vec();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes());
    for c in [pos.x, pos.y, pos.z] {
        out.extend_from_slice(&c.to_le_bytes());
    }
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&checksum(&out).to_le_bytes());
    out
}

fn make_state(payload: &[u8]) -> Vec<u8> {
    let mut out = b"MWST".to_vec();
    out.extend_from_slice(payload);
    out.extend_from_slice(&checksum(&out).to_le_bytes());
    out
}

fn legacy_io() -> (FaultIo, Vec<u8>, Vec<u8>, Vec<u8>) {
    let meta = WorldMeta {
        seed: 77,
        spawn: Some([4, 65, -2]),
        ..Default::default()
    }
    .to_text()
    .into_bytes();
    let r0 = make_region(ChunkPos::new(0, 0, 0), b"chunk-a");
    let r1 = make_region(ChunkPos::new(8, 0, 0), b"chunk-b");
    let st = make_state(b"chest-payload");

    let mut io = FaultIo::new();
    io.write_file("world.txt", &meta).unwrap();
    io.fsync_file("world.txt").unwrap();
    io.write_file("r.0.0.0.mwr", &r0).unwrap();
    io.fsync_file("r.0.0.0.mwr").unwrap();
    io.write_file("r.1.0.0.mwr", &r1).unwrap();
    io.fsync_file("r.1.0.0.mwr").unwrap();
    io.write_file("state.chests.mws", &st).unwrap();
    io.fsync_file("state.chests.mws").unwrap();
    io.fsync_dir().unwrap();
    (io, meta, r0, r1)
}

#[test]
fn import_legacy_crash_at_every_io_step_leaves_full_old_or_full_new() {
    let (base, meta, r0, r1) = legacy_io();
    let st_raw = b"chest-payload";

    // 先无故障跑一遍拿到总 I/O 操作数。
    let mut dry = base.clone();
    let base_ops = dry.ops();
    let rep = import_legacy_io(&mut dry).unwrap();
    assert!(!rep.already);
    assert_eq!(rep.generation, 1);
    let total_ops = dry.ops() - base_ops;
    assert!(total_ops > 5);

    for tear in [Tear::Empty, Tear::Half] {
        for k in 0..=total_ops {
            let mut io = base.clone();
            io.crash_at(base_ops + k);
            let _ = import_legacy_io(&mut io);
            let mut after = io.restart(tear);

            let world = after.read("world.txt").unwrap();
            if world == meta {
                // 桩尚未替换：全部旧布局文件必须完好无损。
                assert_eq!(
                    after.read("r.0.0.0.mwr").unwrap(),
                    r0,
                    "tear={tear:?} k={k}"
                );
                assert_eq!(
                    after.read("r.1.0.0.mwr").unwrap(),
                    r1,
                    "tear={tear:?} k={k}"
                );
                assert!(
                    after.read("state.chests.mws").is_ok(),
                    "tear={tear:?} k={k}"
                );
            } else {
                // 桩已替换：必须是完整的代文件布局第 1 代。
                assert_eq!(world, GENERATIONAL_STUB.as_bytes(), "tear={tear:?} k={k}");
                let store = GenStore::open(&mut after).unwrap();
                assert_eq!(store.generation(), 1, "tear={tear:?} k={k}");
                assert_eq!(store.read_meta().unwrap().unwrap(), meta);
                assert_eq!(store.read_region([0, 0, 0]).unwrap().unwrap(), r0);
                assert_eq!(store.read_region([1, 0, 0]).unwrap().unwrap(), r1);
                assert_eq!(store.read_domain("chests").unwrap().unwrap(), st_raw);
            }

            // 崩溃重启后重跑 import_legacy_io，必须收尾为完整第 1 代且无旧文件残留。
            let finish = import_legacy_io(&mut after).unwrap();
            assert_eq!(finish.generation, 1, "tear={tear:?} k={k}");
            let names = after.list().unwrap();
            assert!(!names.iter().any(|n| n == "r.0.0.0.mwr"), "{names:?}");
            assert!(!names.iter().any(|n| n == "r.1.0.0.mwr"), "{names:?}");
            assert!(!names.iter().any(|n| n == "state.chests.mws"), "{names:?}");
            let store = GenStore::open(&mut after).unwrap();
            assert_eq!(store.read_meta().unwrap().unwrap(), meta);
            assert_eq!(store.read_region([0, 0, 0]).unwrap().unwrap(), r0);
            assert_eq!(store.read_region([1, 0, 0]).unwrap().unwrap(), r1);
            assert_eq!(store.read_domain("chests").unwrap().unwrap(), st_raw);
        }
    }
}
