//! 从 `open` 拆出：`path`、`drop_save_lock`、`display_open_error` 等。

use super::*;

impl Drop for SaveLock {
    fn drop(&mut self) {
        // Windows 的独占句柄未关闭时无法删除文件，需先释放句柄。
        #[cfg(windows)]
        drop(self.file.take());
        let _ = fs::remove_file(&self.path);
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "存档目录访问失败：{e}"),
            Self::Locked(p) => write!(f, "存档目录已被占用：{}", p.display()),
            Self::Save(e) => write!(f, "打开存档失败：{e}"),
            Self::Refused(r) => write!(f, "拒绝打开存档：{r}"),
            Self::UpgradeFailed(r) => write!(f, "存档升级未完成：{:?}", r.outcome),
            Self::LayoutUpgrade(e) => write!(f, "存档布局升级失败：{e:?}"),
            Self::InvalidMeta(msg) => write!(f, "存档元数据校验失败：{msg}"),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<io::Error> for OpenError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<SaveError> for OpenError {
    fn from(e: SaveError) -> Self {
        Self::Save(e)
    }
}

impl From<Refusal> for OpenError {
    fn from(r: Refusal) -> Self {
        Self::Refused(r)
    }
}

/// 独占锁定存档目录，必要时执行迁移与布局升级，打开 [`DirStore`] 并校验元数据。
pub fn open_or_upgrade<O, V>(
    dir: &Path,
    migrations: &Registry,
    targets: &Targets,
    options: &Options,
    open_store: O,
    validate_meta: V,
) -> Result<OpenedSave, OpenError>
where
    O: FnOnce(&Path) -> Result<DirStore, SaveError>,
    V: FnOnce(&WorldMeta) -> Result<(), String>,
{
    let lock = SaveLock::acquire(dir)?;
    let fs = DirFs::new(dir);
    let upgrade = if needs_upgrade(&fs, targets)? {
        let report = upgrade_dir(dir, migrations, targets, options)?;
        match report.outcome {
            Outcome::Migrated | Outcome::NoOp => Some(report),
            Outcome::Refused(reason) => return Err(OpenError::Refused(reason)),
            Outcome::RolledBack(_) => return Err(OpenError::UpgradeFailed(Box::new(report))),
        }
    } else {
        None
    };
    let mut validate = Some(validate_meta);
    let (validated, layout) = maybe_upgrade_layout(dir, targets, options, |m| {
        validate.take().expect("validate called once")(m)
    })?;
    let store = open_store(dir)?;
    if !validated {
        validate.take().expect("validate called once")(store.meta())
            .map_err(OpenError::InvalidMeta)?;
    }
    Ok(OpenedSave {
        store,
        upgrade,
        layout,
        lock,
    })
}

impl SaveLock {
    /// 返回当前持有的锁文件路径。
    pub fn path(&self) -> &Path {
        &self.path
    }
}
