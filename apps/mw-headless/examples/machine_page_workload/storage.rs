//! 用分代存储对照两种机器快照编码，记录落盘文件并重开恢复。
use super::workload::Workload;
use mw_machine::{BlockPages, Factory, MachinesSave, MACHINES_DOMAIN};
use mw_save::paged::{is_page_directory, PAGE_PREFIX};
use mw_save::{DirStore, SaveError, StateStore, WorldMeta};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 在同一个分代写入后端上比较编码布局。外层分组承担提交。
struct EncodingStore<'a> {
    store: &'a mut DirStore,
    paged: bool,
}

impl StateStore for EncodingStore<'_> {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        self.store.read_state(domain)
    }

    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.store.write_state(domain, bytes)
    }

    fn immutable_generations(&self) -> bool {
        self.paged
    }

    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.store.remove_state(domain)
    }
}

fn files(dir: &Path) -> BTreeMap<OsString, u64> {
    fs::read_dir(dir)
        .expect("读取基准目录")
        .map(|entry| {
            let entry = entry.expect("读取基准目录项");
            let meta = entry.metadata().expect("读取基准文件元数据");
            (entry.file_name(), meta)
        })
        .filter_map(|(name, meta)| meta.is_file().then_some((name, meta.len())))
        .collect()
}

pub(crate) struct Sample {
    pub(crate) capture: Duration,
    pub(crate) save: Duration,
    pub(crate) reopen: Duration,
    pub(crate) written_pages: usize,
    pub(crate) new_bytes: u64,
    pub(crate) file_count: usize,
}

pub(crate) struct SaveRun {
    store: DirStore,
    pages: BlockPages,
    pub(crate) paged: bool,
}

impl SaveRun {
    pub(crate) fn new(dir: PathBuf, layout: &Workload, paged: bool) -> Self {
        fs::create_dir(&dir).expect("新建本轮基准目录");
        Self {
            store: DirStore::create(dir, &layout.registry, WorldMeta::default())
                .expect("新建基准存储"),
            pages: BlockPages::default(),
            paged,
        }
    }

    pub(crate) fn measure(&mut self, layout: &Workload, live: &Factory) -> Sample {
        let before = files(self.store.dir());
        let start = Instant::now();
        let snapshot = self
            .pages
            .snapshot_machines(live, Arc::clone(&layout.names));
        let capture = start.elapsed();

        let opened = self.store.begin_group();
        assert!(opened, "基准存储需要分代提交");
        let errors = self.pages.write_machines_snapshot(
            &mut EncodingStore {
                store: &mut self.store,
                paged: self.paged,
            },
            snapshot,
        );
        self.store
            .end_group(opened, errors.is_empty())
            .expect("提交基准存档");
        assert!(errors.is_empty(), "写入机器域失败：{errors:?}");
        let save = start.elapsed();

        let after = files(self.store.dir());
        let new_files = after.iter().filter(|(name, _)| !before.contains_key(*name));
        let page_prefix = format!("state.{PAGE_PREFIX}{MACHINES_DOMAIN}--");
        let mut new_bytes = 0;
        let mut written_pages = 0;
        for (name, bytes) in new_files {
            new_bytes += bytes;
            written_pages += usize::from(name.to_string_lossy().starts_with(page_prefix.as_str()));
        }

        let start = Instant::now();
        let mut reopened =
            DirStore::open_readonly(self.store.dir(), &layout.registry).expect("只读重开基准存档");
        assert_eq!(reopened.generation(), self.store.generation(), "恢复代号");
        let mut restored = layout.factory();
        let mut reader = BlockPages::default();
        let problems = reader.load_machines(
            &mut reopened,
            &mut MachinesSave {
                factory: &mut restored,
                names: layout,
            },
        );
        assert!(problems.is_empty(), "读回机器域失败：{problems:?}");
        layout.install(&mut restored);
        let reopen = start.elapsed();

        let root = reopened
            .read_state(MACHINES_DOMAIN)
            .expect("复核已提交的机器域")
            .expect("缺失机器域");
        assert_eq!(is_page_directory(&root), self.paged, "机器域格式");
        layout.verify_restored(live, &restored);

        Sample {
            capture,
            save,
            reopen,
            written_pages,
            new_bytes,
            file_count: after.len(),
        }
    }
}
