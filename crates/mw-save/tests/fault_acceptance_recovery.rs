//! 存档版本升级/拒绝与 v4 坏代回退自动化验收测试（#1781 场景 2、6）。
//!
//! 覆盖：
//! 2. 旧版 v2 清单与 `MWST` 状态读档后升级为 v4（Fast64），更新版本 v9 拒绝打开且原字节不变；
//! 6. 最新 v4 代的清单、状态域、区域文件、元数据分别损坏时自动回退上一代并报告问题，
//!    且后续写入跳过坏代正常提交新代；全部代损坏时明确报错不捏造空世界。

mod background_common;
use background_common::temp;
use mw_save::generation::{FaultIo, GenStore, Manifest, SaveIo};
use mw_save::{
    decode_state, encode_chunk, encode_region_v1, fnv1a_32, ChunkStore, DirStore, SaveError,
    StateStore, WorldMeta, GENERATIONAL_STUB,
};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, NameTable, Registry};
use std::collections::BTreeMap;
use std::path::Path;

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r.register(BlockDef::solid("base:dirt", 2)).unwrap();
    r
}

fn dir_snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect()
}

fn make_chunk(val: BlockId) -> Chunk {
    let mut c = Chunk::filled(BlockId(1));
    c.set(LocalPos::from_index(3), val);
    c
}

#[test]
fn older_v2_manifest_upgrades_to_v4_and_newer_refuses_untouched() {
    let dir = temp("v2-upgrade-v9-refuse");
    let reg = registry();
    let names = NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:dirt".into(),
    ]);
    let meta = WorldMeta {
        seed: 77,
        names,
        ..WorldMeta::default()
    }
    .to_text();
    let meta_bytes = meta.as_bytes();
    let mut entries = BTreeMap::new();
    let cpos = ChunkPos::new(0, 0, 0);
    let sample = make_chunk(BlockId(2));
    entries.insert(cpos, encode_chunk(&sample, &|id| id));
    let region = encode_region_v1(&entries);
    let payload = b"legacy-pack-state";
    let mut state_v1 = b"MWST".to_vec();
    state_v1.extend_from_slice(payload);
    state_v1.extend_from_slice(&fnv1a_32(&state_v1).to_le_bytes());

    let body = format!(
        "mw-save-manifest 2\ngen 1\nprev none\ntime_ms 0\n\
         meta world.1.txt {} {:08x}\n\
         region 0 0 0 r.0.0.0.1.mwr {} {:08x}\n\
         domain pack_a state.pack_a.1.mws {} {:08x}\n",
        meta_bytes.len(),
        fnv1a_32(meta_bytes),
        region.len(),
        fnv1a_32(&region),
        state_v1.len(),
        fnv1a_32(&state_v1),
    );
    let manifest_v2 = format!("{body}checksum {:08x}\n", fnv1a_32(body.as_bytes()));
    std::fs::write(dir.join("world.txt"), GENERATIONAL_STUB).unwrap();
    std::fs::write(dir.join("world.1.txt"), meta_bytes).unwrap();
    std::fs::write(dir.join("r.0.0.0.1.mwr"), &region).unwrap();
    std::fs::write(dir.join("state.pack_a.1.mws"), &state_v1).unwrap();
    std::fs::write(dir.join("save.1.manifest"), &manifest_v2).unwrap();

    // 旧版 v2 清单与 MWST/v1 区域可正常读取，并在下次写入时升级为 v4（Fast64）。
    let mut store = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(store.generation(), Some(1));
    assert_eq!(store.get(cpos).unwrap().unwrap(), sample);
    let raw_a = store.read_state("pack_a").unwrap().unwrap();
    assert_eq!(decode_state(&raw_a).unwrap(), payload);
    store.begin_batch();
    store.write_state("pack_b", b"new-v4-data").unwrap();
    store.flush().unwrap();
    let gen = store.generation().unwrap();
    assert_eq!(gen, 2);
    drop(store);

    let upgraded_text = std::fs::read_to_string(dir.join(format!("save.{gen}.manifest"))).unwrap();
    assert!(upgraded_text.starts_with("mw-save-manifest 4\n"));
    assert!(upgraded_text.contains("\nalgo fast64\n"));
    let mut reopened = DirStore::open(&dir, &reg).unwrap();
    assert_eq!(reopened.get(cpos).unwrap().unwrap(), sample);
    let raw_a_after = reopened.read_state("pack_a").unwrap().unwrap();
    assert_eq!(decode_state(&raw_a_after).unwrap(), payload);
    assert_eq!(
        reopened.read_state("pack_b").unwrap().unwrap(),
        b"new-v4-data"
    );
    drop(reopened);

    // 新版本清单（v9）与有效旧代并存时：拒绝打开且不改目录内任何字节。
    std::fs::write(
        dir.join(format!("save.{}.manifest", gen + 1)),
        "mw-save-manifest 9\nfuture\n",
    )
    .unwrap();
    let before = dir_snapshot(&dir);
    let err = DirStore::open(&dir, &reg);
    assert!(matches!(err, Err(SaveError::Version(9))));
    assert_eq!(dir_snapshot(&dir), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_newest_v4_generation_falls_back_reports_and_continues() {
    let reg = registry();
    let cpos = ChunkPos::new(0, 0, 0);
    for kind in ["manifest", "domain", "region", "meta"] {
        let dir = temp(&format!("corrupt-v4-{kind}"));
        let mut s = DirStore::create(&dir, &reg, WorldMeta::default()).unwrap();
        s.begin_batch();
        s.put(cpos, &make_chunk(BlockId(1)));
        s.write_state("chests", b"gen1-chest").unwrap();
        s.flush().unwrap();
        let g1 = s.generation().unwrap();

        s.begin_batch();
        s.put(cpos, &make_chunk(BlockId(2)));
        s.write_state("chests", b"gen2-chest").unwrap();
        s.update_meta(|m| {
            m.records.insert("round".into(), "2".into());
        })
        .unwrap();
        s.flush().unwrap();
        let g2 = s.generation().unwrap();
        assert_eq!(g2, g1 + 1);
        drop(s);

        let manifest_text =
            std::fs::read_to_string(dir.join(format!("save.{g2}.manifest"))).unwrap();
        let m = Manifest::from_text(&manifest_text).unwrap();
        let target = match kind {
            "manifest" => format!("save.{g2}.manifest"),
            "domain" => m.domains["chests"].name.clone(),
            "region" => m.regions[&[0, 0, 0]].name.clone(),
            "meta" => m.meta.name.clone(),
            _ => unreachable!(),
        };
        let path = dir.join(&target);
        let mut bytes = std::fs::read(&path).unwrap();
        if kind == "region" {
            bytes.truncate(bytes.len() / 2);
        } else {
            let i = bytes.len() / 2;
            bytes[i] ^= 0x5a;
        }
        std::fs::write(&path, &bytes).unwrap();

        let mut reopened = DirStore::open(&dir, &reg).unwrap();
        assert_eq!(reopened.generation(), Some(g1), "{kind}");
        assert!(
            reopened
                .problems()
                .iter()
                .any(|p| p.contains(&format!("第 {g2} 代"))),
            "{kind}: {:?}",
            reopened.problems()
        );
        assert_eq!(
            reopened.read_state("chests").unwrap().unwrap(),
            b"gen1-chest"
        );

        // 回退后继续保存应跳过损坏代写出完整新代，再次打开无报错。
        reopened.begin_batch();
        reopened.write_state("chests", b"gen3-chest").unwrap();
        reopened.flush().unwrap();
        let g3 = reopened.generation().unwrap();
        assert_eq!(g3, g2 + 1);
        drop(reopened);

        let mut after = DirStore::open(&dir, &reg).unwrap();
        assert_eq!(after.generation(), Some(g3), "{kind}");
        assert!(
            after.problems().is_empty(),
            "{kind}: {:?}",
            after.problems()
        );
        assert_eq!(after.read_state("chests").unwrap().unwrap(), b"gen3-chest");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // 全部代均损坏时必须返回错误，不得悄悄捏造空世界。
    let mut s = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.commit(1).unwrap();
    let mut io = s.into_io();
    io.remove("world.1.txt").unwrap();
    io.write_file("world.1.txt", b"broken").unwrap();
    assert!(matches!(GenStore::open(io), Err(SaveError::Corrupt(_))));
}
