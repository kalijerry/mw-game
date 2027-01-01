//! 开档扫描只在同一轮、同一份不可变引用之间复用校验。

use mw_save::generation::{FaultIo, GenStore, Manifest, SaveIo};
use mw_save::SaveError;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Reads {
    io: FaultIo,
    domains: AtomicUsize,
}

impl SaveIo for Reads {
    fn parallel_reader(&self) -> Option<&(dyn SaveIo + Sync)> {
        Some(self)
    }
    fn list(&self) -> Result<Vec<String>, SaveError> {
        self.io.list()
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        if name.ends_with(".mws") {
            self.domains.fetch_add(1, Ordering::Relaxed);
        }
        self.io.read(name)
    }
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        self.io.len(name)
    }
    fn write_file(&mut self, _: &str, _: &[u8]) -> Result<(), SaveError> {
        panic!("开档不能写盘")
    }
    fn fsync_file(&mut self, _: &str) -> Result<(), SaveError> {
        panic!("开档不能同步")
    }
    fn rename(&mut self, _: &str, _: &str) -> Result<(), SaveError> {
        panic!("开档不能改名")
    }
    fn remove(&mut self, _: &str) -> Result<(), SaveError> {
        panic!("开档不能删除")
    }
    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        panic!("开档不能同步")
    }
}

fn generations() -> FaultIo {
    let mut store = GenStore::open(FaultIo::new()).unwrap();
    let mut tx = store.begin_commit();
    tx.set_meta(vec![1]);
    for i in 0..600 {
        tx.put_domain(&format!("part{i:03}"), vec![1]);
    }
    tx.put_domain_in("base-cave", "part000", vec![2]);
    tx.commit(0).unwrap();
    let mut tx = store.begin_commit();
    tx.put_domain("part599", vec![3]);
    tx.commit(1).unwrap();
    store.into_io()
}

#[test]
fn shared_files_checked_once_but_reopening_rechecks() {
    // 故意重复调度最后一批，漏掉第一批。读档仍必须逐份校验，且只读一次。
    mw_save::generation::set_scan_scheduler(|n, check| {
        check(n - 1);
        check(n - 1);
    });
    let mut reads = Reads {
        io: generations(),
        domains: AtomicUsize::new(0),
    };
    let store = GenStore::open(&mut reads).unwrap();
    assert_eq!(store.generation(), 2);
    assert!(store.problems().is_empty());
    drop(store);
    // 600 个主维度文件、一个其他维度文件、旧代独有的一个文件。
    assert_eq!(reads.domains.load(Ordering::Relaxed), 602);
    reads.io.write_file("state.part599.2.mws", &[9]).unwrap();
    let recovered = GenStore::open(&mut reads).unwrap();
    assert!(recovered.fell_back());
    assert_eq!(recovered.generation(), 1);
    assert_eq!(recovered.read_domain("part599").unwrap(), Some(vec![1]));
}

#[test]
fn same_name_and_length_with_different_checksum_cannot_reuse() {
    let mut io = generations();
    let bytes = io.read("save.1.manifest").unwrap();
    let mut old = Manifest::from_text(std::str::from_utf8(&bytes).unwrap()).unwrap();
    old.domains.get_mut("part001").unwrap().sum ^= 1;
    io.write_file("save.1.manifest", old.to_text().as_bytes())
        .unwrap();
    let store = GenStore::open(io).unwrap();
    assert_eq!(store.generation(), 2);
    assert_eq!(store.problems().len(), 1);
    assert!(store.problems()[0].contains("state.part001.1.mws"));
}

#[test]
fn broken_shared_files_reject_both_generations_in_manifest_order() {
    let mut io = generations();
    for file in ["state.part440.1.mws", "state.part012.1.mws"] {
        io.write_file(file, &[8]).unwrap();
    }
    let reads = Reads {
        io,
        domains: AtomicUsize::new(0),
    };
    let err = GenStore::open(reads).err().unwrap().to_string();
    assert_eq!(err.matches("state.part012.1.mws").count(), 2);
    assert!(!err.contains("state.part440.1.mws"));
}
