//! 分页域多维隔离、逐 I/O 崩溃与撕裂恢复、未来版本拒开及固定代读者回收测试（#1239）。

mod background_common;
use background_common::{chunk, pos, to_saved};
use mw_save::background::{PageSnapshot, Saver};
use mw_save::backup;
use mw_save::generation::{DirIo, FaultIo, GenStore, SaveIo, Tear, MAIN_DIM};
use mw_save::paged::{is_page_directory, read_paged_with, write_paged, PageLedger, MAX_PAGE_BYTES};
use mw_save::{SaveError, StateStore, Writer};
use std::collections::BTreeMap;
use std::sync::Arc;

struct BytesPage(Vec<u8>);
impl PageSnapshot for BytesPage {
    fn approx_bytes(&self) -> usize {
        self.0.len()
    }
    fn encode(&self) -> Vec<u8> {
        self.0.clone()
    }
}

type FullDigest = Vec<(String, Vec<u8>)>;

fn full_digest(s: &GenStore<FaultIo>) -> FullDigest {
    let mut out = vec![("meta".into(), s.read_meta().unwrap().unwrap())];
    let m = s.manifest().unwrap();
    for d in m.domains.keys() {
        out.push((format!("d:{d}"), s.read_domain(d).unwrap().unwrap()));
    }
    for r in m.regions.keys() {
        out.push((format!("r:{r:?}"), s.read_region(*r).unwrap().unwrap()));
    }
    for (dim, d) in m.dim_domains.keys() {
        out.push((
            format!("dd:{dim}:{d}"),
            s.read_domain_in(dim, d).unwrap().unwrap(),
        ));
    }
    for (dim, r) in m.dim_regions.keys() {
        out.push((
            format!("dr:{dim}:{r:?}"),
            s.read_region_in(dim, *r).unwrap().unwrap(),
        ));
    }
    out
}

#[test]
fn dual_dim_negative_coords_and_stepwise_fault_injection() {
    let mut s = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\nv 1\n".to_vec());
    tx.commit(0).unwrap();
    let mut sv = Saver::new(s);
    // 第 1 代基线：主维与 nether 在完全相同的 (domain, key) 写入不同内容，带负坐标区块。
    sv.stage_dirty_page("synth", 7, 1, Arc::new(BytesPage(vec![0xA1; 32])))
        .unwrap();
    sv.stage_dim_dirty_page(
        "base-nether",
        "synth",
        7,
        1,
        Arc::new(BytesPage(vec![0xB1; 32])),
    )
    .unwrap();
    sv.stage_chunk(pos(-5), chunk(1));
    sv.stage_domain("dormant", Arc::from(vec![0xD0; 16]));
    sv.barrier(&to_saved(), 10).unwrap();
    let base = sv.finish().into_io();
    let old = full_digest(&GenStore::open(base.clone()).unwrap());

    // 第 2 代：跨页移动、删空页、更新双维、修改负坐标区块，同时保持 dormant 不变。
    let run_gen2 = |io: FaultIo| {
        let mut sv = Saver::new(GenStore::open(io).unwrap());
        sv.stage_meta(Arc::from(b"seed 1\nv 2\n".to_vec()));
        sv.stage_remove_page("synth", 7);
        sv.stage_dirty_page("synth", 9, 2, Arc::new(BytesPage(vec![0xA2; 32])))
            .unwrap();
        sv.stage_dim_dirty_page(
            "base-nether",
            "synth",
            7,
            2,
            Arc::new(BytesPage(vec![0xB2; 32])),
        )
        .unwrap();
        sv.stage_chunk(pos(-5), chunk(2));
        let _ = sv.barrier(&to_saved(), 20);
        sv.finish().into_io()
    };

    let done = run_gen2(base.clone());
    assert!(!done.crashed());
    let new = full_digest(&GenStore::open(done.clone()).unwrap());
    assert_ne!(old, new);
    let total = done.ops() - base.ops();
    assert!(total > 8);

    for k in 0..total {
        for tear in [Tear::Empty, Tear::Half] {
            let mut io = base.clone();
            io.crash_at(base.ops() + k);
            let crashed = run_gen2(io);
            assert!(crashed.crashed(), "k={k}");
            let restarted = crashed.restart(tear);
            let mut opened = GenStore::open(restarted.clone()).unwrap();
            assert!(
                opened.problems().is_empty(),
                "k={k} {tear:?}: {:?}",
                opened.problems()
            );
            let got = full_digest(&opened);
            assert!(got == old || got == new, "k={k} {tear:?}: mixed gen");
            opened.cleanup_orphans().unwrap();
            assert!(!opened
                .into_io()
                .list()
                .unwrap()
                .iter()
                .any(|n| n.ends_with(".tmp")));
        }
    }

    // 验证双维同键内容相互独立。
    let final_s = GenStore::open(done).unwrap();
    let read_dim = |dim: &str| {
        let d = final_s.read_domain_in(dim, "synth").unwrap().unwrap();
        read_paged_with(&mut |n| final_s.read_domain_in(dim, n), "synth", &d)
            .unwrap()
            .pages
    };
    assert_eq!(read_dim(MAIN_DIM), vec![(9, 2, vec![0xA2; 32])]);
    assert_eq!(read_dim("base-nether"), vec![(7, 2, vec![0xB2; 32])]);
    assert_eq!(
        final_s.read_domain("dormant").unwrap().unwrap(),
        vec![0xD0; 16]
    );
}

#[derive(Default)]
struct MemState(BTreeMap<String, Vec<u8>>);
impl StateStore for MemState {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), SaveError> {
        self.0.insert(d.into(), b.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, d: &str) -> Result<(), SaveError> {
        self.0.remove(d);
        Ok(())
    }
    fn immutable_generations(&self) -> bool {
        true
    }
}

#[test]
fn rejects_missing_duplicate_oversized_and_future_directory_version() {
    let mut mem = MemState::default();
    let mut ledger = PageLedger::default();
    // 超大页拒写，存储保持空。
    let big = write_paged(&mut mem, "items", b"", &[(0, 1)], &mut ledger, &mut |_| {
        vec![0; MAX_PAGE_BYTES]
    });
    assert!(big.is_err());
    assert!(mem.0.is_empty());

    // 重复页键拒写。
    let dup_in = write_paged(
        &mut mem,
        "items",
        b"",
        &[(1, 1), (1, 2)],
        &mut ledger,
        &mut |_| vec![1; 4],
    );
    assert!(dup_in.is_err());

    // 正常写两页后测试缺页与目录内重复页键。
    let w = write_paged(
        &mut mem,
        "items",
        b"",
        &[(0, 1), (1, 1)],
        &mut ledger,
        &mut |_| vec![5; 8],
    )
    .unwrap();
    let dir_bytes = w.directory.clone();
    assert!(is_page_directory(&dir_bytes));
    let mut missing = MemState(mem.0.clone());
    missing.0.remove("pg--items--0000000000000001");
    assert!(read_paged_with(&mut |n| missing.read_state(n), "items", &dir_bytes).is_err());

    // 构造目录内含重复页键的 MWPD。
    let mut raw = Writer::new();
    raw.u32(1).bytes(b"").u32(2);
    for _ in 0..2 {
        raw.u64(0).u64(1).u64(1).u32(0);
    }
    let mut dup_dir = b"MWPD".to_vec();
    dup_dir.extend(raw.finish());
    assert!(read_paged_with(&mut |n| mem.read_state(n), "items", &dup_dir).is_err());

    // 未来目录格式版本（v99）：read_paged 与 write_paged 都必须返回 Version(99) 且不得覆盖。
    let mut fv = Writer::new();
    fv.u32(99).bytes(b"").u32(0);
    let mut future_dir = b"MWPD".to_vec();
    future_dir.extend(fv.finish());
    mem.0.insert("items".into(), future_dir.clone());
    assert!(matches!(
        read_paged_with(&mut |n| mem.read_state(n), "items", &future_dir),
        Err(SaveError::Version(99))
    ));
    assert!(matches!(
        write_paged(
            &mut mem,
            "items",
            b"",
            &[(0, 2)],
            &mut ledger,
            &mut |_| vec![1]
        ),
        Err(SaveError::Version(99))
    ));
    assert_eq!(mem.0["items"], future_dir);
}

#[test]
fn pinned_reader_survives_gc_backup_and_preserves_disabled_domain() {
    let dir = background_common::temp("paged-pin-gc");
    std::fs::write(dir.join("world.txt"), mw_save::GENERATIONAL_STUB.as_bytes()).unwrap();
    let mut s = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.put_domain("disabled", vec![0xEE; 20]);
    tx.commit(0).unwrap();
    let mut sv = Saver::new(s);
    sv.stage_dirty_page("synth", 0, 1, Arc::new(BytesPage(vec![1; 32])))
        .unwrap();
    sv.barrier(&to_saved(), 10).unwrap();
    let g_pin = sv.last_generation.unwrap();
    let pinned = sv
        .pin_current(Box::new(DirIo::open_readonly(&dir).unwrap()))
        .unwrap();

    // 连续提交 4 代触发 GC；固定代与停用域必须都完好。
    for rev in 2..=5u64 {
        sv.stage_dirty_page("synth", 0, rev, Arc::new(BytesPage(vec![rev as u8; 32])))
            .unwrap();
        sv.barrier(&to_saved(), rev * 10).unwrap();
    }
    assert!(dir.join(format!("save.{g_pin}.manifest")).exists());
    assert_eq!(pinned.generation(), g_pin);
    assert_eq!(
        pinned.read_paged_domain("synth").unwrap().unwrap().pages[0].2,
        vec![1; 32]
    );
    assert_eq!(
        pinned.read_domain("disabled").unwrap().unwrap(),
        vec![0xEE; 20]
    );

    // 备份最新代并验证其中包含停用域与最新分页内容。
    let bname = backup::create_backup(&dir, 100, 2).unwrap();
    let bdir = dir.join(backup::BACKUPS_DIR).join(bname);
    let bs = GenStore::open(DirIo::open_readonly(&bdir).unwrap()).unwrap();
    assert_eq!(bs.read_domain("disabled").unwrap().unwrap(), vec![0xEE; 20]);
    let bdir_bytes = bs.read_domain("synth").unwrap().unwrap();
    assert_eq!(
        read_paged_with(&mut |n| bs.read_domain(n), "synth", &bdir_bytes)
            .unwrap()
            .pages[0]
            .2,
        vec![5; 32]
    );

    // 释放固定代读者并再提交一代：旧固定代清单应被安全回收，停用域仍在。
    drop(pinned);
    sv.stage_dirty_page("synth", 0, 6, Arc::new(BytesPage(vec![6; 32])))
        .unwrap();
    sv.barrier(&to_saved(), 60).unwrap();
    assert!(!dir.join(format!("save.{g_pin}.manifest")).exists());
    let live = GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
    assert_eq!(
        live.read_domain("disabled").unwrap().unwrap(),
        vec![0xEE; 20]
    );
    let _ = std::fs::remove_dir_all(&dir);
}
