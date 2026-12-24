//! 面向宿主的存档打开封装：独占目录锁、升级预判、事务升级、打开存储与元数据校验。
//!
//! 本模块只依赖 `mw-save` 与标准库，不反向依赖世界生成器或其他规则库；
//! 生成器版本钉选等语义校验由调用方通过 `validate_meta` 回调注入。

use crate::{
    layout::maybe_upgrade_layout, needs_upgrade, upgrade_dir, DirFs, LayoutReport, MigrateError,
    Options, Outcome, Refusal, Registry, Report, Targets,
};
use mw_save::{DirStore, SaveError, WorldMeta};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// 独占打开存档目录时使用的锁文件名。
pub use crate::plan::LOCK_FILE;
mod path_2;
pub use path_2::open_or_upgrade;

/// 存档目录的独占锁守卫。
///
/// 通过原子 `create_new`（Windows 为 `share_mode(0)` 独占句柄）创建锁文件，拒绝并发打开；
/// 在 Unix 上会识别已退出进程的陈旧锁并在重试前清理。离开作用域时自动删除锁文件。
#[derive(Debug)]
pub struct SaveLock {
    path: PathBuf,
    #[cfg(windows)]
    file: Option<fs::File>,
}

#[cfg(unix)]
fn parse_lock_pid(text: &str) -> Option<u32> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("pid=")?.trim().parse::<u32>().ok())
}

#[cfg(unix)]
fn is_pid_dead(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if Path::new("/proc").is_dir() {
        return !Path::new(&format!("/proc/{pid}")).exists();
    }
    std::process::Command::new("ps")
        .args(["-p", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| !s.success())
}

#[cfg(unix)]
fn is_stale_lock(path: &Path) -> bool {
    const STALE_UNPARSEABLE_AGE: std::time::Duration = std::time::Duration::from_secs(5);
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return true,
        Err(_) => return false,
    };
    if let Some(pid) = parse_lock_pid(&text) {
        if pid == std::process::id() {
            return false;
        }
        return if pid > 0 {
            is_pid_dead(pid)
        } else {
            fs::metadata(path)
                .and_then(|m| m.modified())
                .and_then(|t| t.elapsed().map_err(|_| io::Error::other("clock")))
                .is_ok_and(|age| age > STALE_UNPARSEABLE_AGE)
        };
    }
    fs::metadata(path)
        .and_then(|m| m.modified())
        .and_then(|t| t.elapsed().map_err(|_| io::Error::other("clock")))
        .is_ok_and(|age| age > STALE_UNPARSEABLE_AGE)
}

#[cfg(windows)]
fn acquire_file(dir: &Path, path: &Path) -> Result<fs::File, OpenError> {
    use std::os::windows::fs::OpenOptionsExt;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let mut file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .share_mode(0)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => {
            return Err(OpenError::Locked(dir.to_path_buf()));
        }
        Err(e) => return Err(OpenError::Io(e)),
    };
    let content = format!("pid={}\n", std::process::id());
    if let Err(e) = file
        .set_len(0)
        .and_then(|()| file.write_all(content.as_bytes()))
        .and_then(|()| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(OpenError::Io(e));
    }
    Ok(file)
}

#[cfg(not(windows))]
fn create_lock_file(path: &Path) -> io::Result<fs::File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(not(windows))]
fn acquire_file(dir: &Path, path: &Path) -> Result<fs::File, OpenError> {
    let mut file = match create_lock_file(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            #[cfg(unix)]
            {
                if is_stale_lock(path) {
                    let _ = fs::remove_file(path);
                    match create_lock_file(path) {
                        Ok(f) => f,
                        Err(e2) if e2.kind() == io::ErrorKind::AlreadyExists => {
                            return Err(OpenError::Locked(dir.to_path_buf()));
                        }
                        Err(e2) => return Err(OpenError::Io(e2)),
                    }
                } else {
                    return Err(OpenError::Locked(dir.to_path_buf()));
                }
            }
            #[cfg(not(unix))]
            {
                return Err(OpenError::Locked(dir.to_path_buf()));
            }
        }
        Err(e) => return Err(OpenError::Io(e)),
    };
    let content = format!("pid={}\n", std::process::id());
    if let Err(e) = file
        .write_all(content.as_bytes())
        .and_then(|()| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(OpenError::Io(e));
    }
    Ok(file)
}

impl SaveLock {
    /// 获取 `dir` 的独占锁。若目录不存在、不是目录或已被占用，则返回对应错误。
    pub fn acquire(dir: &Path) -> Result<Self, OpenError> {
        let meta = fs::metadata(dir)?;
        if !meta.is_dir() {
            return Err(OpenError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "save path is not a directory",
            )));
        }
        let path = dir.join(LOCK_FILE);
        let file = acquire_file(dir, &path)?;
        #[cfg(windows)]
        {
            Ok(Self {
                path,
                file: Some(file),
            })
        }
        #[cfg(not(windows))]
        {
            drop(file);
            Ok(Self { path })
        }
    }
}

/// [`open_or_upgrade`] 与 [`SaveLock::acquire`] 返回的错误类型。
#[derive(Debug)]
pub enum OpenError {
    /// 文件系统 I/O 错误。
    Io(io::Error),
    /// 存档目录已被其他句柄独占锁定。
    Locked(PathBuf),
    /// 底层存档读写或格式错误。
    Save(SaveError),
    /// 预判或迁移拒绝打开（如版本过新、缺少迁移路径或元数据损坏）。
    Refused(Refusal),
    /// 迁移事务执行失败并已尝试回滚或恢复中断事务。
    UpgradeFailed(Box<Report>),
    /// 旧布局到代文件布局的升级失败。
    LayoutUpgrade(MigrateError),
    /// 调用方提供的元数据校验（例如生成器版本钉选校验）未通过。
    InvalidMeta(String),
}

/// [`open_or_upgrade`] 成功后的返回值，持有目录存储、可选升级报告与独占锁守卫。
pub struct OpenedSave {
    /// 已打开且校验通过的目录存储。
    pub store: DirStore,
    /// 若本次打开执行了迁移，则为对应的迁移报告；否则为 `None`。
    pub upgrade: Option<Report>,
    /// 若本次打开执行了旧布局升级，则为对应的布局升级报告；否则为 `None`。
    pub layout: Option<LayoutReport>,
    /// 必须在存储使用期间持续持有的目录锁守卫。
    pub lock: SaveLock,
}
