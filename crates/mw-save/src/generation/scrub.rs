//! 开档后台区域校验巡检：校验第 `N` 代全部区域文件校验和，通过前钉住初始 `N-1` 代。

use super::io::SaveIo;
use super::manifest::{FileRef, Manifest};
use crate::error::SaveError;
use crate::region::checksum;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

/// 后台区域校验巡检的状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScrubState {
    /// 巡检尚未完成。
    Running,
    /// 全部区域文件通过完整长度与校验和验证，可解除初始 `N-1` 钉住。
    Passed,
    /// 巡检发现静默位翻转、缺失或读取失败；必须保留初始 `N-1` 并上报。
    Failed(Vec<String>),
}

/// 校验单个清单引用的文件；`full` 为真时读完全文并核对校验和。
pub(super) fn verify_ref(io: &dyn SaveIo, f: &FileRef, full: bool) -> Result<Vec<u8>, SaveError> {
    let bad = |what: &str| SaveError::Corrupt(format!("{}：{what}", f.name));
    if io.len(&f.name)? != Some(f.len) {
        return Err(bad("缺失或字节数不符"));
    }
    if !full {
        return Ok(Vec::new());
    }
    let bytes = io.read(&f.name)?;
    if checksum(&bytes) != f.sum {
        return Err(bad("校验不符"));
    }
    Ok(bytes)
}

/// 同步校验指定清单中全部区域文件（含主维度与额外维度）。返回全部错误信息。
pub fn scrub_regions(io: &dyn SaveIo, manifest: &Manifest, cancel: &AtomicBool) -> Vec<String> {
    let mut errors = Vec::new();
    for f in manifest
        .regions
        .values()
        .chain(manifest.dim_regions.values())
    {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if let Err(e) = verify_ref(io, f, true) {
            errors.push(format!("第 {} 代区域巡检失败：{e}", manifest.gen));
        }
    }
    errors
}

/// 后台巡检线程句柄；析构时发出取消信号并等待线程退出，防止句柄泄漏或竞态删除目录。
pub struct ScrubHandle {
    shared: Arc<(Mutex<ScrubState>, Condvar)>,
    cancel: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl ScrubHandle {
    /// 在后台线程启动对 `manifest` 全部区域文件的校验和巡检。
    pub fn spawn<Io>(io: Io, manifest: Manifest) -> Self
    where
        Io: SaveIo + Send + 'static,
    {
        let shared = Arc::new((Mutex::new(ScrubState::Running), Condvar::new()));
        let shared_bg = shared.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_bg = cancel.clone();
        let join = thread::Builder::new()
            .name("mw-save-scrub".into())
            .spawn(move || {
                let errors = scrub_regions(&io, &manifest, &cancel_bg);
                if !cancel_bg.load(Ordering::Relaxed) {
                    let result = if errors.is_empty() {
                        ScrubState::Passed
                    } else {
                        ScrubState::Failed(errors)
                    };
                    let (lock, cvar) = &*shared_bg;
                    if let Ok(mut guard) = lock.lock() {
                        *guard = result;
                        cvar.notify_all();
                    }
                }
            })
            .ok();
        if join.is_none() {
            if let Ok(mut guard) = shared.0.lock() {
                *guard = ScrubState::Failed(vec!["无法启动后台区域巡检线程".into()]);
            }
        }
        Self {
            shared,
            cancel,
            join,
        }
    }

    /// 非阻塞轮询巡检结果。
    pub fn poll(&mut self) -> ScrubState {
        let state = self.shared.0.lock().map_or_else(
            |_| ScrubState::Failed(vec!["巡检状态锁已损坏".into()]),
            |g| g.clone(),
        );
        if !matches!(state, ScrubState::Running) {
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
        state
    }

    /// 阻塞等待巡检完成并返回最终状态。
    pub fn wait(&mut self) -> ScrubState {
        let (lock, cvar) = &*self.shared;
        let state = match lock.lock() {
            Ok(mut guard) => {
                while matches!(*guard, ScrubState::Running) {
                    guard = match cvar.wait(guard) {
                        Ok(g) => g,
                        Err(e) => {
                            let _ = e;
                            return ScrubState::Failed(vec!["巡检等待锁已损坏".into()]);
                        }
                    };
                }
                guard.clone()
            }
            Err(_) => ScrubState::Failed(vec!["巡检状态锁已损坏".into()]),
        };
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        state
    }
}

impl Drop for ScrubHandle {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}
