//! 整域 <-> 分页域副本双向转换与旧读者版本保护测试（#1239）。

use mw_migrate::{
    convert_whole_to_paged, export_paged_to_whole, MigrateError, PagedConvertSpec, SplitPages,
};
use mw_save::generation::{DirIo, GenStore, MAIN_DIM};
use mw_save::paged::{is_page_directory, MAX_PAGE_BYTES};
use mw_save::{is_generational_stub, SaveError, GENERATIONAL_STUB};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn temp(tag: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("mw-migrate-paged-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// 合成整域格式：状态记录（含负坐标）+ 预约 + 回执，全部按无损字节序列编解码。
fn make_whole_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    // 根字段：2 条预约 + 2 条回执。
    let reservations = [(10u64, 80u32), (11, 20)];
    let receipts = [(100u64, 1u8), (101, 2)];
    out.extend_from_slice(&(reservations.len() as u32).to_le_bytes());
    for (id, qty) in reservations {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&qty.to_le_bytes());
    }
    out.extend_from_slice(&(receipts.len() as u32).to_le_bytes());
    for (op, code) in receipts {
        out.extend_from_slice(&op.to_le_bytes());
        out.push(code);
    }
    // 记录列表：含负坐标，按页键 = (x >> 4) 桶划分。
    let records = [(-32i32, 1u64), (-17, 2), (0, 3), (15, 4), (48, 5)];
    out.extend_from_slice(&(records.len() as u32).to_le_bytes());
    for (x, val) in records {
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    out
}

fn split_synth(bytes: &[u8]) -> Result<SplitPages, String> {
    let mut pos = 0usize;
    let take_u32 = |p: &mut usize| -> Result<u32, String> {
        let s = bytes.get(*p..*p + 4).ok_or("eof")?;
        *p += 4;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    let res_n = take_u32(&mut pos)? as usize;
    pos += res_n * 12;
    let rec_n = take_u32(&mut pos)? as usize;
    pos += rec_n * 9;
    let root = bytes[..pos].to_vec();
    let count = take_u32(&mut pos)? as usize;
    let mut buckets: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
    for _ in 0..count {
        let raw = bytes.get(pos..pos + 12).ok_or("eof")?;
        pos += 12;
        let x = i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let key = (x.div_euclid(16) as i64 as u64) & 0xFFFF_FFFF;
        buckets.entry(key).or_default().extend_from_slice(raw);
    }
    let pages = buckets.into_iter().map(|(k, v)| (k, 1, v)).collect();
    Ok((root, pages))
}

fn join_synth(root: &[u8], pages: &[(u64, u64, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut recs: Vec<[u8; 12]> = Vec::new();
    for (_, _, p) in pages {
        if p.len() % 12 != 0 {
            return Err("页长度不是记录倍长".into());
        }
        for chunk in p.chunks_exact(12) {
            let mut arr = [0u8; 12];
            arr.copy_from_slice(chunk);
            recs.push(arr);
        }
    }
    recs.sort_by_key(|a| i32::from_le_bytes([a[0], a[1], a[2], a[3]]));
    let mut out = root.to_vec();
    out.extend_from_slice(&(recs.len() as u32).to_le_bytes());
    for r in recs {
        out.extend_from_slice(&r);
    }
    Ok(out)
}

fn make_source_save(dir: &std::path::Path, whole: &[u8], with_extra_dim: bool) {
    let mut s = GenStore::open(DirIo::new(dir).unwrap()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 7\n".to_vec());
    tx.put_region([-1, 0, -2], b"terrain-main".to_vec());
    tx.put_domain("synth", whole.to_vec());
    tx.put_domain("disabled_main", vec![0xCA; 24]);
    if with_extra_dim {
        tx.put_domain_in("base-nether", "disabled_dim", vec![0xFE; 18]);
    }
    tx.commit(42).unwrap();
    std::fs::write(dir.join("world.txt"), GENERATIONAL_STUB.as_bytes()).unwrap();
}

#[test]
fn round_trip_whole_to_paged_and_back_preserves_state_and_disabled_bytes() {
    let src = temp("rt-src");
    let paged_dir = temp("rt-paged");
    let back_dir = temp("rt-back");
    let whole = make_whole_bytes();
    make_source_save(&src, &whole, true);

    let spec = PagedConvertSpec {
        dim: MAIN_DIM,
        domain: "synth",
        split: &split_synth,
        join: &join_synth,
    };
    let r1 = convert_whole_to_paged(&src, &paged_dir, &spec).unwrap();
    assert_eq!(r1.pages, 3);
    assert_eq!(r1.whole_bytes, whole.len());
    assert_eq!(r1.preserved_domains, 2);
    assert_eq!(r1.preserved_regions, 1);

    // 源目录未被原地修改，仍为整域。
    let src_store = GenStore::open(DirIo::open_readonly(&src).unwrap()).unwrap();
    assert!(!is_page_directory(
        &src_store.read_domain("synth").unwrap().unwrap()
    ));

    // 目标含额外维度：world.txt 桩升至 v3，阻止旧开发版误开。
    let stub = std::fs::read_to_string(paged_dir.join("world.txt")).unwrap();
    assert!(is_generational_stub(&stub));
    assert!(stub.starts_with("mw-world-save 3\n"));
    let paged_store = GenStore::open(DirIo::open_readonly(&paged_dir).unwrap()).unwrap();
    assert!(is_page_directory(
        &paged_store.read_domain("synth").unwrap().unwrap()
    ));
    assert_eq!(
        paged_store.read_domain("disabled_main").unwrap().unwrap(),
        vec![0xCA; 24]
    );
    assert_eq!(
        paged_store
            .read_domain_in("base-nether", "disabled_dim")
            .unwrap()
            .unwrap(),
        vec![0xFE; 18]
    );
    assert_eq!(
        paged_store.read_region([-1, 0, -2]).unwrap().unwrap(),
        b"terrain-main"
    );

    // 反向导出为整域并核对页域已清除、预约/回执/停用域逐字节一致。
    let r2 = export_paged_to_whole(&paged_dir, &back_dir, &spec).unwrap();
    assert_eq!(r2.pages, 0);
    assert_eq!(r2.whole_bytes, whole.len());
    let back_store = GenStore::open(DirIo::open_readonly(&back_dir).unwrap()).unwrap();
    assert_eq!(back_store.read_domain("synth").unwrap().unwrap(), whole);
    assert!(!back_store
        .manifest()
        .unwrap()
        .domains
        .keys()
        .any(|k| k.starts_with("pg--synth--")));
    assert_eq!(
        back_store.read_domain("disabled_main").unwrap().unwrap(),
        vec![0xCA; 24]
    );
    assert_eq!(
        back_store
            .read_domain_in("base-nether", "disabled_dim")
            .unwrap()
            .unwrap(),
        vec![0xFE; 18]
    );
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&paged_dir);
    let _ = std::fs::remove_dir_all(&back_dir);
}

#[test]
fn conversion_refuses_future_version_and_oversized_page_without_touching_source() {
    let src = temp("err-src");
    let dst = temp("err-dst");
    let whole = make_whole_bytes();
    make_source_save(&src, &whole, false);
    let oversize = |_: &[u8]| -> Result<SplitPages, String> {
        Ok((Vec::new(), vec![(0, 1, vec![0; MAX_PAGE_BYTES])]))
    };
    let bad_spec = PagedConvertSpec {
        dim: MAIN_DIM,
        domain: "synth",
        split: &oversize,
        join: &join_synth,
    };
    assert!(convert_whole_to_paged(&src, &dst, &bad_spec).is_err());
    assert!(!dst.join("world.txt").exists());
    let src_io = DirIo::open_readonly(&src).unwrap();
    assert_eq!(
        GenStore::open(src_io)
            .unwrap()
            .read_domain("synth")
            .unwrap()
            .unwrap(),
        whole
    );

    // 未来 MWPD 版本在反向导出时必须报 Version(99)。
    let fv_src = temp("fv-src");
    let fv_dst = temp("fv-dst");
    let mut future = b"MWPD".to_vec();
    future.extend_from_slice(&99u32.to_le_bytes());
    future.extend_from_slice(&0u32.to_le_bytes());
    future.extend_from_slice(&0u32.to_le_bytes());
    let mut s = GenStore::open(DirIo::new(&fv_src).unwrap()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.put_domain("synth", future);
    tx.commit(0).unwrap();
    std::fs::write(fv_src.join("world.txt"), GENERATIONAL_STUB.as_bytes()).unwrap();
    let spec = PagedConvertSpec {
        dim: MAIN_DIM,
        domain: "synth",
        split: &split_synth,
        join: &join_synth,
    };
    match export_paged_to_whole(&fv_src, &fv_dst, &spec) {
        Err(MigrateError::Save(SaveError::Version(99))) => {}
        other => panic!("expected Version(99), got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&src);
    let _ = std::fs::remove_dir_all(&dst);
    let _ = std::fs::remove_dir_all(&fv_src);
    let _ = std::fs::remove_dir_all(&fv_dst);
}
