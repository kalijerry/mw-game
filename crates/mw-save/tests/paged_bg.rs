//! 后台不可变脏页编码、单调序号、队列饱和、失败重试与四类字节预算测试（#1239）。

mod background_common;
use background_common::{chunk, pos, to_saved, Switches};
use mw_save::background::{Kick, PageSnapshot, SaveLimits, Saver};
use mw_save::generation::{DirIo, GenStore, MAIN_DIM};
use mw_save::paged::{page_domain_name, read_paged_with, MAX_PAGE_BYTES};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct SynthPage {
    value: u8,
    size: usize,
    temp_extra: usize,
    encodes: Arc<AtomicUsize>,
}

impl SynthPage {
    fn new(value: u8, size: usize, encodes: &Arc<AtomicUsize>) -> Arc<Self> {
        Arc::new(Self {
            value,
            size,
            temp_extra: 0,
            encodes: Arc::clone(encodes),
        })
    }

    fn with_temp(
        value: u8,
        size: usize,
        temp_extra: usize,
        encodes: &Arc<AtomicUsize>,
    ) -> Arc<Self> {
        Arc::new(Self {
            value,
            size,
            temp_extra,
            encodes: Arc::clone(encodes),
        })
    }
}

impl PageSnapshot for SynthPage {
    fn approx_bytes(&self) -> usize {
        self.size
    }

    fn temp_bytes(&self) -> usize {
        self.size + self.temp_extra
    }

    fn encode(&self) -> Vec<u8> {
        self.encodes.fetch_add(1, Ordering::SeqCst);
        vec![self.value; self.size]
    }
}

fn baseline(
    name: &str,
) -> (
    std::path::PathBuf,
    Saver<background_common::GateIo>,
    Switches,
) {
    let dir = background_common::temp(name);
    let mut s = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    let mut tx = s.begin_commit();
    tx.set_meta(b"seed 1\n".to_vec());
    tx.commit(0).unwrap();
    let sw = Switches::default();
    let io = background_common::GateIo {
        inner: DirIo::new(&dir).unwrap(),
        sw: sw.clone(),
    };
    (dir, Saver::new(GenStore::open(io).unwrap()), sw)
}

fn load_synth(dir: &std::path::Path, dim: &str, domain: &str) -> Vec<(u64, u64, Vec<u8>)> {
    let s = GenStore::open(DirIo::open_readonly(dir).unwrap()).unwrap();
    let directory = s.read_domain_in(dim, domain).unwrap().unwrap();
    read_paged_with(&mut |n| s.read_domain_in(dim, n), domain, &directory)
        .unwrap()
        .pages
}

#[test]
fn background_encodes_only_dirty_page_and_commits_with_terrain() {
    let (dir, mut sv, _) = baseline("paged-bg-dirty");
    let encodes = Arc::new(AtomicUsize::new(0));
    sv.stage_page_root("synth", Arc::from(b"v1".as_slice()));
    for k in 0..4u64 {
        sv.stage_dirty_page("synth", k, 1, SynthPage::new(k as u8 + 1, 64, &encodes))
            .unwrap();
    }
    // 交接前主线程绝未调用 encode。
    assert_eq!(encodes.load(Ordering::SeqCst), 0);
    sv.barrier(&to_saved(), 10).unwrap();
    assert_eq!(encodes.load(Ordering::SeqCst), 4);
    let g1 = sv.last_generation.unwrap();

    // 空变更提交：零编码、零新代。
    sv.barrier(&to_saved(), 20).unwrap();
    assert_eq!(encodes.load(Ordering::SeqCst), 4);
    assert_eq!(sv.last_generation.unwrap(), g1);

    // 跨页移动（改页 1、新建页 4、删空页 0）与地形区块同代提交。
    sv.stage_dirty_page("synth", 1, 2, SynthPage::new(11, 64, &encodes))
        .unwrap();
    sv.stage_dirty_page("synth", 4, 2, SynthPage::new(44, 64, &encodes))
        .unwrap();
    sv.stage_remove_page("synth", 0);
    sv.stage_chunk(pos(-2), chunk(7));
    sv.barrier(&to_saved(), 30).unwrap();
    assert_eq!(encodes.load(Ordering::SeqCst), 6);
    assert_eq!(sv.last_generation.unwrap(), g1 + 1);

    let pages = load_synth(&dir, MAIN_DIM, "synth");
    let keys: Vec<u64> = pages.iter().map(|p| p.0).collect();
    assert_eq!(keys, vec![1, 2, 3, 4]);
    assert_eq!(pages[0].2, vec![11; 64]);
    assert_eq!(pages[3].2, vec![44; 64]);
    let s = GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
    assert!(s
        .read_domain(&page_domain_name("synth", 0))
        .unwrap()
        .is_none());
    assert!(s.read_region([-1, 0, 0]).unwrap().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paged_delete_recreate_delete_ignores_late_ack_and_keeps_latest_delete() {
    let (dir, mut sv, sw) = baseline("paged-bg-del-seq");
    let encodes = Arc::new(AtomicUsize::new(0));
    sv.stage_dirty_page("synth", 5, 1, SynthPage::new(1, 32, &encodes))
        .unwrap();
    sv.stage_dim_dirty_page(
        "base-nether",
        "synth",
        5,
        1,
        SynthPage::new(2, 32, &encodes),
    )
    .unwrap();
    sv.barrier(&to_saved(), 1).unwrap();

    sw.set_hold(true);
    // 第一笔删除进入在途。
    sv.stage_remove_page("synth", 5);
    sv.stage_dim_remove_page("base-nether", "synth", 5);
    assert_eq!(sv.kick(&to_saved(), 2), Kick::Sent);
    sw.wait_entered();
    // 在途期间重建并排队第二批，再删除。
    sv.stage_dirty_page("synth", 5, 2, SynthPage::new(9, 32, &encodes))
        .unwrap();
    sv.stage_dim_dirty_page(
        "base-nether",
        "synth",
        5,
        2,
        SynthPage::new(8, 32, &encodes),
    )
    .unwrap();
    assert_eq!(sv.kick(&to_saved(), 3), Kick::Sent);
    sv.stage_remove_page("synth", 5);
    sv.stage_dim_remove_page("base-nether", "synth", 5);

    sw.set_hold(false);
    sv.barrier(&to_saved(), 4).unwrap();
    assert!(load_synth(&dir, MAIN_DIM, "synth").is_empty());
    assert!(load_synth(&dir, "base-nether", "synth").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paged_inflight_overwrite_queue_saturation_and_failure_retry() {
    let (dir, mut sv, sw) = baseline("paged-bg-retry");
    let encodes = Arc::new(AtomicUsize::new(0));
    sw.set_hold(true);
    sv.stage_dirty_page("synth", 0, 1, SynthPage::new(1, 40, &encodes))
        .unwrap();
    assert_eq!(sv.kick(&to_saved(), 1), Kick::Sent);
    sw.wait_entered();
    // 排队第二批，再触发通道满载（Busy），同时覆写页 0 为 rev 2。
    assert_eq!(sv.kick(&to_saved(), 2), Kick::Sent);
    assert_eq!(sv.kick(&to_saved(), 3), Kick::Busy);
    sv.stage_dirty_page("synth", 0, 2, SynthPage::new(22, 40, &encodes))
        .unwrap();
    sw.set_hold(false);
    sv.barrier(&to_saved(), 4).unwrap();
    assert_eq!(load_synth(&dir, MAIN_DIM, "synth")[0].2, vec![22; 40]);

    // 连续三次写失败：保留全部脏页并告警，恢复后重试成功。
    sw.fail.store(true, Ordering::SeqCst);
    sv.stage_dirty_page("synth", 0, 3, SynthPage::new(33, 40, &encodes))
        .unwrap();
    for _ in 0..3 {
        assert!(sv.barrier(&to_saved(), 5).is_err());
    }
    assert!(sv.failing());
    sw.fail.store(false, Ordering::SeqCst);
    sv.barrier(&to_saved(), 6).unwrap();
    assert_eq!(sv.failures(), 0);
    assert_eq!(load_synth(&dir, MAIN_DIM, "synth")[0].2, vec![33; 40]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn byte_budget_counts_frozen_pending_inflight_and_temp_encoding() {
    let (dir, mut sv, sw) = baseline("paged-bg-budget");
    let encodes = Arc::new(AtomicUsize::new(0));
    sv.set_limits(SaveLimits {
        soft_chunks: 99,
        soft_bytes: 500,
        hard_chunks: 99,
        hard_bytes: 1200,
    });
    // 单笔超硬预算立即拒收，避免永久等待。
    let huge = sv.stage_dirty_page("synth", 9, 1, SynthPage::with_temp(1, 800, 500, &encodes));
    assert!(huge.is_err());
    // 超过 MAX_PAGE_BYTES 同样拒收。
    let over_max = sv.stage_dirty_page(
        "synth",
        9,
        1,
        SynthPage::new(1, MAX_PAGE_BYTES + 1, &encodes),
    );
    assert!(over_max.is_err());

    sv.stage_domain("small", Arc::from(vec![5u8; 100]));
    sv.stage_dirty_page("synth", 1, 1, SynthPage::with_temp(1, 200, 150, &encodes))
        .unwrap();
    let b = sv.budget();
    assert_eq!(b.frozen_pages, 200);
    assert_eq!(b.pending_writes, 100);
    assert_eq!(b.temp_encoding, 350);
    assert_eq!(b.total(), 650);
    assert!(sv.needs_early_kick());

    sw.set_hold(true);
    assert_eq!(sv.kick(&to_saved(), 1), Kick::Sent);
    sw.wait_entered();
    assert!(sv.budget().in_flight >= 650);
    assert_eq!(sv.kick(&to_saved(), 2), Kick::Sent);
    assert!(sv.pause_evictions());

    sw.set_hold(false);
    sv.barrier(&to_saved(), 3).unwrap();
    let done = sv.budget();
    assert_eq!(done.frozen_pages, 0);
    assert_eq!(done.pending_writes, 0);
    assert_eq!(done.in_flight, 0);
    assert_eq!(done.temp_encoding, 0);
    assert!(done.peak_temp_encoding >= 350);
    let _ = std::fs::remove_dir_all(&dir);
}
