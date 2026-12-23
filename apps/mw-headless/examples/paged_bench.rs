//! 10 万条合成记录真实磁盘分页基准：对照整域、全编码切片、直写脏页与后台脏页编码（#1239）。
//!
//! 运行：`cargo run --release --locked -p mw-save --example paged_bench -- [目录] [记录数=100000] [每页条数=100]`

use mw_save::background::{PageSnapshot, Saver};
use mw_save::generation::{DirIo, GenStore, MAIN_DIM};
use mw_save::paged::{read_paged_with, write_paged, PageLedger};
use mw_save::{DirStore, StateStore, WorldMeta};
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const DOMAIN: &str = "synth";
const REC_BYTES: usize = 64;

struct FrozenPage(Arc<[u8]>);
impl PageSnapshot for FrozenPage {
    fn approx_bytes(&self) -> usize {
        self.0.len()
    }
    fn encode(&self) -> Vec<u8> {
        self.0.to_vec()
    }
}

fn registry() -> Registry {
    let mut r = Registry::new();
    r.register(BlockDef::solid("base:stone", 1)).unwrap();
    r
}

fn dir_stats(dir: &Path) -> (usize, BTreeMap<String, u64>) {
    let mut map = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        if let Ok(m) = entry.metadata() {
            if m.is_file() {
                map.insert(entry.file_name().to_string_lossy().into_owned(), m.len());
            }
        }
    }
    (map.len(), map)
}

fn new_bytes(before: &BTreeMap<String, u64>, after: &BTreeMap<String, u64>) -> u64 {
    after
        .iter()
        .filter(|(k, _)| !before.contains_key(*k))
        .map(|(_, v)| *v)
        .sum()
}

fn make_pages(count: usize, per_page: usize, val: u8) -> BTreeMap<u64, Vec<u8>> {
    let mut pages = BTreeMap::new();
    let n_pages = count.div_ceil(per_page);
    for p in 0..n_pages {
        let recs = (count - p * per_page).min(per_page);
        pages.insert(p as u64, vec![val; recs * REC_BYTES]);
    }
    pages
}

fn report(dir: &Path, label: &str, logical: usize, f: impl FnOnce() -> usize) {
    let (_, before) = dir_stats(dir);
    let t0 = Instant::now();
    let encoded = f();
    let dt = t0.elapsed();
    let (nfiles, after) = dir_stats(dir);
    let written = new_bytes(&before, &after);
    let amp = if logical == 0 {
        0.0
    } else {
        written as f64 / logical as f64
    };
    println!(
        "  {label:<10} 耗时 {:>8.2}ms | 编码页 {encoded:>4} | 新写 {written:>9}B | 写放大 {amp:>7.2}x | 文件 {nfiles:>4}",
        dt.as_secs_f64() * 1000.0
    );
}

fn bench_whole(root: &Path, count: usize, reg: &dyn BlockRegistry) {
    let dir = root.join("whole");
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, reg, WorldMeta::default()).unwrap();
    let mut data = vec![1u8; count * REC_BYTES];
    println!("[整域基准]");
    report(&dir, "首存", data.len(), || {
        store.write_state(DOMAIN, &data).unwrap();
        1
    });
    report(&dir, "零变更", 0, || {
        store.write_state(DOMAIN, &data).unwrap();
        1
    });
    data[0] = 2;
    report(&dir, "改1条", REC_BYTES, || {
        store.write_state(DOMAIN, &data).unwrap();
        1
    });
    for i in 0..10 {
        data[i * (count / 10) * REC_BYTES] = 3;
    }
    report(&dir, "散改10条", 10 * REC_BYTES, || {
        store.write_state(DOMAIN, &data).unwrap();
        1
    });
    data.fill(4);
    report(&dir, "全脏", data.len(), || {
        store.write_state(DOMAIN, &data).unwrap();
        1
    });
    drop(store);
    let t0 = Instant::now();
    let mut reopened = DirStore::open(&dir, reg).unwrap();
    let got = reopened.read_state(DOMAIN).unwrap().unwrap();
    assert_eq!(got.len(), count * REC_BYTES);
    println!(
        "  冷开档读回 耗时 {:>8.2}ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
}

fn bench_paged_sync(root: &Path, count: usize, per_page: usize, reg: &dyn BlockRegistry) {
    let dir = root.join("paged_sync");
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, reg, WorldMeta::default()).unwrap();
    let mut pages = make_pages(count, per_page, 1);
    let mut revs: Vec<(u64, u64)> = pages.keys().map(|&k| (k, 1)).collect();
    let mut ledger = PageLedger::default();
    let save_once = |store: &mut DirStore,
                     pages: &BTreeMap<u64, Vec<u8>>,
                     revs: &[(u64, u64)],
                     ledger: &mut PageLedger| {
        let g = store.begin_group();
        let w = write_paged(store, DOMAIN, b"v1", revs, ledger, &mut |k| {
            pages[&k].clone()
        })
        .unwrap();
        store.end_group(g, true).unwrap();
        w.encoded
    };
    println!("[直写脏页 write_paged + PageLedger]");
    report(&dir, "首存", count * REC_BYTES, || {
        save_once(&mut store, &pages, &revs, &mut ledger)
    });
    report(&dir, "零变更", 0, || {
        save_once(&mut store, &pages, &revs, &mut ledger)
    });
    pages.get_mut(&0).unwrap()[0] = 2;
    revs[0].1 += 1;
    report(&dir, "改1页", REC_BYTES, || {
        save_once(&mut store, &pages, &revs, &mut ledger)
    });
    let step = revs.len() / 10;
    for i in 0..10 {
        let k = (i * step) as u64;
        pages.get_mut(&k).unwrap()[0] = 3;
        revs[i * step].1 += 1;
    }
    report(&dir, "散改10页", 10 * REC_BYTES, || {
        save_once(&mut store, &pages, &revs, &mut ledger)
    });
    for (i, (&k, v)) in pages.iter_mut().enumerate() {
        v.fill(4);
        revs[i].1 += 1;
        let _ = k;
    }
    report(&dir, "全脏", count * REC_BYTES, || {
        save_once(&mut store, &pages, &revs, &mut ledger)
    });
    drop(store);
    let t0 = Instant::now();
    let mut reopened = DirStore::open(&dir, reg).unwrap();
    let d = reopened.read_state(DOMAIN).unwrap().unwrap();
    let loaded = read_paged_with(&mut |n| reopened.read_state(n), DOMAIN, &d).unwrap();
    let total: usize = loaded.pages.iter().map(|p| p.2.len()).sum();
    assert_eq!(total, count * REC_BYTES);
    println!(
        "  冷开档读回 耗时 {:>8.2}ms ({} 页)",
        t0.elapsed().as_secs_f64() * 1000.0,
        loaded.pages.len()
    );
}

fn bench_paged_bg(root: &Path, count: usize, per_page: usize) {
    let dir = root.join("paged_bg");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut gs = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = gs.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.commit(0).unwrap();
    let mut sv = Saver::new(gs);
    let to_saved: Arc<[BlockId]> = Arc::from([]);
    let pages = make_pages(count, per_page, 1);
    println!("[后台脏页编码 Saver::stage_dirty_page]");
    report(&dir, "首存", count * REC_BYTES, || {
        sv.stage_page_root(DOMAIN, Arc::from(b"v1".as_slice()));
        for (&k, v) in &pages {
            sv.stage_dirty_page(DOMAIN, k, 1, Arc::new(FrozenPage(Arc::from(v.as_slice()))))
                .unwrap();
        }
        sv.barrier(&to_saved, 1).unwrap();
        pages.len()
    });
    report(&dir, "零变更", 0, || {
        sv.barrier(&to_saved, 2).unwrap();
        0
    });
    report(&dir, "改1页", REC_BYTES, || {
        let mut p = pages[&0].clone();
        p[0] = 2;
        sv.stage_dirty_page(DOMAIN, 0, 2, Arc::new(FrozenPage(Arc::from(p))))
            .unwrap();
        sv.barrier(&to_saved, 3).unwrap();
        1
    });
    let step = pages.len() / 10;
    report(&dir, "散改10页", 10 * REC_BYTES, || {
        for i in 0..10 {
            let k = (i * step) as u64;
            let mut p = pages[&k].clone();
            p[0] = 3;
            sv.stage_dirty_page(DOMAIN, k, 3, Arc::new(FrozenPage(Arc::from(p))))
                .unwrap();
        }
        sv.barrier(&to_saved, 4).unwrap();
        10
    });
    report(&dir, "全脏", count * REC_BYTES, || {
        for (&k, v) in &pages {
            sv.stage_dirty_page(
                DOMAIN,
                k,
                4,
                Arc::new(FrozenPage(Arc::from(vec![4u8; v.len()]))),
            )
            .unwrap();
        }
        sv.barrier(&to_saved, 5).unwrap();
        pages.len()
    });
    let peak_temp = sv.budget().peak_temp_encoding;
    drop(sv);
    let t0 = Instant::now();
    let reopened = GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
    let d = reopened.read_domain_in(MAIN_DIM, DOMAIN).unwrap().unwrap();
    let loaded =
        read_paged_with(&mut |n| reopened.read_domain_in(MAIN_DIM, n), DOMAIN, &d).unwrap();
    let total: usize = loaded.pages.iter().map(|p| p.2.len()).sum();
    assert_eq!(total, count * REC_BYTES);
    println!(
        "  冷开档读回 耗时 {:>8.2}ms ({} 页, peak_temp={peak_temp}B)",
        t0.elapsed().as_secs_f64() * 1000.0,
        loaded.pages.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = args
        .first()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("mw-paged-bench-{}", std::process::id()))
        });
    let count: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let per_page: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);
    std::fs::create_dir_all(&root).unwrap();
    let reg = registry();
    println!(
        "记录={count} 每条={REC_BYTES}B 每页={per_page}条 页数={}",
        count.div_ceil(per_page)
    );
    bench_whole(&root, count, &reg);
    bench_paged_sync(&root, count, per_page, &reg);
    bench_paged_bg(&root, count, per_page);
    let _ = std::fs::remove_dir_all(&root);
}
