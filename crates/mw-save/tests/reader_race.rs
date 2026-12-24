//! 读档与另一线程的提交撞在一起：读到一半旧代被回收，不能当成损坏。

use mw_save::generation::{DirIo, GenStore, SaveIo};
use mw_save::SaveError;
use std::cell::{Cell, RefCell};

/// 前 `commits` 次列目录之后，让写盘方插进来提交若干代（回收掉刚列出的旧代）。
struct Racing {
    inner: DirIo,
    writer: RefCell<GenStore<DirIo>>,
    commits: Cell<u32>,
    per_list: u8,
}

impl Racing {
    fn new(dir: &std::path::Path, races: u32, per_list: u8) -> Self {
        let mut writer = GenStore::open(DirIo::new(dir).unwrap()).unwrap();
        for i in 0..2 {
            commit(&mut writer, i);
        }
        Self {
            inner: DirIo::open_readonly(dir).unwrap(),
            writer: RefCell::new(writer),
            commits: Cell::new(races),
            per_list,
        }
    }
}

fn commit(store: &mut GenStore<DirIo>, n: u8) {
    let mut tx = store.begin_commit();
    tx.set_meta(vec![b'm', n]);
    tx.put_domain("players", vec![b'p', n]);
    tx.commit(0).unwrap();
}

impl SaveIo for Racing {
    fn list(&self) -> Result<Vec<String>, SaveError> {
        let names = self.inner.list()?;
        if self.commits.get() > 0 {
            self.commits.set(self.commits.get() - 1);
            let mut writer = self.writer.borrow_mut();
            for _ in 0..self.per_list {
                // 内容每代都不同，否则不会产生新代。
                let n = writer.generation() as u8 + 10;
                commit(&mut writer, n);
            }
        }
        Ok(names)
    }
    fn read(&self, name: &str) -> Result<Vec<u8>, SaveError> {
        self.inner.read(name)
    }
    fn len(&self, name: &str) -> Result<Option<u64>, SaveError> {
        self.inner.len(name)
    }
    fn write_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.inner.write_file(name, bytes)
    }
    fn fsync_file(&mut self, name: &str) -> Result<(), SaveError> {
        self.inner.fsync_file(name)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), SaveError> {
        self.inner.rename(from, to)
    }
    fn remove(&mut self, name: &str) -> Result<(), SaveError> {
        self.inner.remove(name)
    }
    fn fsync_dir(&mut self) -> Result<(), SaveError> {
        self.inner.fsync_dir()
    }
}

/// 一次提交删掉的是较旧的一代，两次提交把列出来的两代都删掉。
#[test]
fn a_commit_during_open_is_not_reported_as_damage() {
    for per_list in [1, 2] {
        for races in [1, 3] {
            let dir = std::env::temp_dir()
                .join(format!("mw-race-{per_list}-{races}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let io = Racing::new(&dir, races, per_list);
            let store = GenStore::open(io).unwrap();
            assert!(
                store.problems().is_empty(),
                "{per_list}/{races}：{:?}",
                store.problems()
            );
            let latest = 2 + u64::from(races) * u64::from(per_list);
            assert_eq!(store.generation(), latest, "{per_list}/{races}");
        }
    }
}

/// 真实线程：一边不停提交（区域文件也在换），一边反复只读打开。
#[test]
fn readers_stay_clean_while_another_thread_commits() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = std::env::temp_dir().join(format!("mw-race-threads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut writer = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    commit(&mut writer, 0);
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            for i in 0..300u32 {
                commit(&mut writer, (i % 251) as u8 + 1);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            stop.store(true, Ordering::SeqCst);
        });
        let mut opens = 0;
        while !stop.load(Ordering::SeqCst) || opens == 0 {
            let store = GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
            assert!(!store.fell_back(), "{:?}", store.problems());
            opens += 1;
        }
    });
}

/// 最新一代真坏了仍要认出来；只是更早的一代坏了不算读到旧内容。
#[test]
fn only_a_broken_latest_generation_counts_as_falling_back() {
    let dir = std::env::temp_dir().join(format!("mw-race-broken-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut writer = GenStore::open(DirIo::new(&dir).unwrap()).unwrap();
    commit(&mut writer, 1);
    commit(&mut writer, 2);
    let open = || GenStore::open(DirIo::open_readonly(&dir).unwrap()).unwrap();
    let older = std::fs::read(dir.join("save.1.manifest")).unwrap();
    std::fs::write(dir.join("save.1.manifest"), b"junk").unwrap();
    assert!(!open().fell_back());
    assert_eq!(open().generation(), 2);
    std::fs::write(dir.join("save.1.manifest"), older).unwrap();
    std::fs::write(dir.join("save.2.manifest"), b"junk").unwrap();
    assert!(open().fell_back());
    assert_eq!(open().generation(), 1);
}
