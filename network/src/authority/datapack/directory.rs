//! 从宿主选定的目录读取一个完整的数据包批次。

use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use mw_cheats::datapack::{validate_entry_id, DataPackError};

use super::{DataPackEntry, DataPackInput, ResourceCategory};

const MANIFEST_NAME: &str = "pack.txt";

struct PackFiles {
    directory: PathBuf,
    manifest: String,
    entries: Vec<DataPackEntry>,
}

pub(super) fn with_batch<T>(
    root: &Path,
    apply: impl FnOnce(&[DataPackInput<'_>], &[&Path]) -> Result<T>,
) -> Result<T> {
    // 移除尾部分隔符，避免元数据查询把根符号链接当作目录访问。
    let root: PathBuf = root.components().collect();
    ensure!(
        local_metadata(&root)?.is_dir(),
        "expected a data pack root directory at '{}'",
        root.display()
    );
    let root = canonical_path(&root)?;
    let packs = sorted_children(&root)?
        .into_iter()
        .map(|path| read_pack(&root, &path))
        .collect::<Result<Vec<_>>>()?;
    let inputs: Vec<_> = packs
        .iter()
        .map(|pack| DataPackInput {
            manifest: &pack.manifest,
            entries: &pack.entries,
        })
        .collect();
    let sources: Vec<_> = packs.iter().map(|pack| pack.directory.as_path()).collect();
    apply(&inputs, &sources).map_err(|err| {
        if matches!(
            err.downcast_ref::<DataPackError>(),
            Some(DataPackError::ParseFailed {
                category: ResourceCategory::Recipes,
                ..
            })
        ) {
            return err;
        }
        err.context(format!("data pack batch '{}'", root.display()))
    })
}

fn read_pack(root: &Path, path: &Path) -> Result<PackFiles> {
    let (dir, metadata) = inspect_child(root, path)?;
    ensure!(
        metadata.is_dir(),
        "expected a data pack directory at '{}'",
        path.display()
    );
    let mut manifest = None;
    let mut entries = Vec::new();
    for child in sorted_children(&dir)? {
        let name = path_name(&child)?;
        let (checked, metadata) = inspect_child(root, &child)?;
        if name == MANIFEST_NAME {
            ensure!(
                metadata.is_file(),
                "expected a data pack manifest file at '{}'",
                child.display()
            );
            manifest = Some(read_text(&checked)?);
        } else {
            let category = ResourceCategory::from_word(name)
                .with_context(|| format!("unknown data pack category '{}'", child.display()))?;
            ensure!(
                metadata.is_dir(),
                "expected a data pack category directory at '{}'",
                child.display()
            );
            read_category(root, &checked, category, "", &mut entries)?;
        }
    }
    let manifest =
        manifest.with_context(|| format!("missing {MANIFEST_NAME} in '{}'", dir.display()))?;
    Ok(PackFiles {
        directory: dir,
        manifest,
        entries,
    })
}

fn read_category(
    root: &Path,
    dir: &Path,
    category: ResourceCategory,
    prefix: &str,
    entries: &mut Vec<DataPackEntry>,
) -> Result<()> {
    for child in sorted_children(dir)? {
        let name = path_name(&child)?;
        let (checked, metadata) = inspect_child(root, &child)?;
        let segment = if metadata.is_dir() {
            name
        } else {
            name.strip_suffix(".json")
                .filter(|stem| !stem.is_empty())
                .with_context(|| {
                    format!("expected a JSON resource file at '{}'", child.display())
                })?
        };
        let id = if prefix.is_empty() {
            segment.to_owned()
        } else {
            format!("{prefix}/{segment}")
        };
        // 目录也受现有条目标识长度约束，因此递归深度有界。
        validate_entry_id(&id)
            .with_context(|| format!("invalid resource path '{}'", child.display()))?;
        if metadata.is_dir() {
            read_category(root, &checked, category, &id, entries)?;
        } else {
            if category == ResourceCategory::WorldgenOverrides {
                ensure!(
                    metadata.len() <= mw_worldgen::landscape::MAX_FILE_BYTES as u64,
                    "worldgen resource '{}' exceeds 64 KiB",
                    checked.display()
                );
            }
            entries.push(DataPackEntry {
                category,
                id,
                payload: read_text(&checked)?,
            });
        }
    }
    Ok(())
}

fn path_name(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|name| name.to_str())
        .with_context(|| format!("invalid data pack path '{}'", path.display()))
}

fn sorted_children(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut children = fs::read_dir(dir)
        .with_context(|| format!("cannot open data pack directory '{}'", dir.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("cannot list data pack directory '{}'", dir.display()))?;
    children.sort_unstable();
    Ok(children)
}

fn inspect_child(root: &Path, path: &Path) -> Result<(PathBuf, Metadata)> {
    ensure!(
        path.starts_with(root),
        "data pack path escapes root at '{}'",
        path.display()
    );
    let metadata = local_metadata(path)?;
    let checked = canonical_path(path)?;
    ensure!(
        checked.starts_with(root),
        "data pack path escapes root at '{}'",
        path.display()
    );
    Ok((checked, metadata))
}

fn local_metadata(path: &Path) -> Result<Metadata> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("cannot inspect data pack path '{}'", path.display()))?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        ensure!(
            metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "data pack path is a reparse point at '{}'",
            path.display()
        );
    }
    ensure!(
        metadata.is_dir() || metadata.is_file(),
        "expected a regular data pack file or directory at '{}'",
        path.display()
    );
    Ok(metadata)
}

fn canonical_path(path: &Path) -> Result<PathBuf> {
    fs::canonicalize(path)
        .with_context(|| format!("cannot resolve data pack path '{}'", path.display()))
}

fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path)
        .with_context(|| format!("cannot read UTF-8 data pack file '{}'", path.display()))
}
