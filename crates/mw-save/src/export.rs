//! 世界存档一键导出：将有效世界目录（不含 `backups/` 与临时文件）原子复制到导出目录。

use crate::backup::{copy_dir_files, path_occupied};
use crate::error::SaveError;
use crate::manage::{ensure_world_dir, validate_slug};
use std::fs;
use std::path::{Path, PathBuf};

/// 将 `root/<slug>` 导出为 `export_root/<slug>-export-<stamp>`，返回新创建的导出目录路径。
///
/// 复用与复制存档一致的安全检查：校验单段 `slug`、拒绝符号链接、跳过 `backups/`，
/// 先写入隐藏临时目录后再原子改名，任一步骤失败均会清理临时目录。
pub fn export_world(
    root: &Path,
    slug: &str,
    export_root: &Path,
    stamp: u64,
) -> Result<PathBuf, SaveError> {
    validate_slug(slug)?;
    let src = root.join(slug);
    ensure_world_dir(&src, slug)?;
    if export_root.try_exists()? {
        let meta = fs::symlink_metadata(export_root)?;
        if !meta.file_type().is_dir() {
            return Err(SaveError::Corrupt("导出目标不是普通目录".into()));
        }
    } else {
        fs::create_dir_all(export_root)?;
    }
    let name = format!("{slug}-export-{stamp}");
    let dst = export_root.join(&name);
    if path_occupied(&dst)? {
        return Err(SaveError::Corrupt(format!("导出目录已存在：{name}")));
    }
    let tmp = export_root.join(format!(".tmp-export-{slug}-{}-{stamp}", std::process::id()));
    if path_occupied(&tmp)? {
        fs::remove_dir_all(&tmp)?;
    }
    fs::create_dir(&tmp)?;
    let res = (|| {
        copy_dir_files(&src, &tmp, None, false)?;
        crate::backup_dirs::copy_subdirs(&src, &tmp)?;
        fs::rename(&tmp, &dst).map_err(SaveError::from)
    })();
    if res.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    res.map(|()| dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_world_copies_files_skips_backups_and_rejects_bad_slug() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "mw-save-export-test-{}-{nanos}",
            std::process::id()
        ));
        let root = base.join("saves");
        let export_root = base.join("exports");
        let world = root.join("alpha");
        fs::create_dir_all(world.join("backups/b.1")).unwrap();
        fs::write(world.join("world.txt"), "seed=42\n").unwrap();
        fs::write(world.join("backups/b.1/world.txt"), "old\n").unwrap();

        let exported = export_world(&root, "alpha", &export_root, 123).unwrap();
        assert_eq!(exported, export_root.join("alpha-export-123"));
        assert_eq!(
            fs::read_to_string(exported.join("world.txt")).unwrap(),
            "seed=42\n"
        );
        assert!(!exported.join("backups").exists());
        assert!(export_world(&root, "../alpha", &export_root, 124).is_err());
        assert!(export_world(&root, "alpha", &export_root, 123).is_err());
        assert!(export_world(&root, "missing", &export_root, 125).is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
