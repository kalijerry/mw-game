//! 存档目录布局查询与快照文件清单辅助（兼容旧布局与代文件布局）。

use crate::error::SaveError;
use crate::generation::{DirIo, GenStore};
use crate::gens::is_stub;
use crate::meta::WorldMeta;
use crate::{region, state};
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::path::Path;

/// 目录是否是世界存档（旧布局与代文件布局均含 `world.txt`）。
pub fn is_world_dir(dir: &Path) -> bool {
    dir.is_dir() && dir.join("world.txt").is_file()
}

/// 目录是否是代文件布局存档（只读判定）。
pub fn is_generational_dir(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("world.txt")).is_ok_and(|t| is_stub(&t))
}

/// 列出旧布局快照需要检查或拷贝的文件名（不含 `world.txt` 与日志）。
pub fn legacy_snapshot_files(positions: &[ChunkPos], domains: &[&str]) -> Vec<String> {
    let mut names = BTreeSet::new();
    for &pos in positions {
        names.insert(region::file_name(region::region_of(pos)));
    }
    for d in domains {
        names.insert(state::file_name(d));
    }
    names.into_iter().collect()
}

/// 读存档目录的世界元数据：旧布局读 `world.txt`，代文件布局只读最新完整一代的元数据。
pub fn read_world_meta(dir: &Path) -> Result<WorldMeta, SaveError> {
    let text = std::fs::read_to_string(dir.join("world.txt"))?;
    if !is_stub(&text) {
        return WorldMeta::from_text(&text);
    }
    let store = GenStore::open(DirIo::open_readonly(dir)?)?;
    let bytes = store
        .read_meta()?
        .ok_or_else(|| SaveError::Corrupt("代文件存档没有元数据".into()))?;
    let text = String::from_utf8(bytes).map_err(|_| SaveError::Corrupt("元数据不是文本".into()))?;
    WorldMeta::from_text(&text)
}

/// 改写世界元数据：旧布局原子改 `world.txt`，代文件布局提交新的一代。
pub(crate) fn write_world_meta(dir: &Path, meta: &WorldMeta) -> Result<(), SaveError> {
    let text = std::fs::read_to_string(dir.join("world.txt"))?;
    if !is_stub(&text) {
        return crate::backup::write_atomic(&dir.join("world.txt"), meta.to_text().as_bytes());
    }
    let mut store = GenStore::open(DirIo::new(dir)?)?;
    let mut tx = store.begin_commit();
    tx.set_meta(meta.to_text().into_bytes());
    tx.commit(0).map(|_| ())
}

/// 代文件布局下，当前代所需的文件名：当前代清单、它引用的全部文件和桩。
/// 旧布局，或存档已经读不出返回 `None`。
pub fn current_files(dir: &Path) -> Option<BTreeSet<String>> {
    let text = std::fs::read_to_string(dir.join("world.txt")).ok()?;
    if !is_stub(&text) {
        return None;
    }
    let store = GenStore::open(DirIo::open_readonly(dir).ok()?).ok()?;
    let m = store.manifest()?;
    let mut names: BTreeSet<String> = BTreeSet::from(["world.txt".to_string()]);
    names.insert(format!("save.{}.manifest", m.gen));
    names.extend(m.files().map(String::from));
    Some(names)
}

/// 拷贝旧布局目录的已落盘区域、状态域与 `world.txt` 到 `out`。
pub(crate) fn copy_legacy_terrain(
    src: &Path,
    out: &crate::store::DirStore,
) -> Result<(), SaveError> {
    for file in std::fs::read_dir(src)? {
        let file = file?;
        let name = file.file_name();
        let Some(n) = name.to_str().filter(|s| {
            (s.starts_with("r.") && s.ends_with(".mwr"))
                || (s.starts_with("state.") && s.ends_with(".mws"))
        }) else {
            continue;
        };
        let dst = out.dir().join(n);
        if !file.file_type()?.is_file() || dst.try_exists()? {
            return Err(SaveError::Corrupt(format!("区域文件无法另存 {n}")));
        }
        let bytes = std::fs::read(file.path())?;
        if n.starts_with("state.") {
            state::decode(&bytes)?;
        } else {
            let entries = region::decode(&bytes)?;
            for pos in entries.keys() {
                if region::file_name(region::region_of(*pos)) != n {
                    return Err(SaveError::Corrupt(format!("区块与区域文件不符 {n}")));
                }
            }
        }
        crate::backup::write_atomic(&dst, &bytes)?;
    }
    crate::backup::write_atomic(
        &out.dir().join("world.txt"),
        out.meta().to_text().as_bytes(),
    )
}

impl crate::store::DirStore {
    /// 另存代文件布局世界的已落盘地形：把当前代的区域和状态域提交成新目录的第 1 代。
    pub(crate) fn fork_generational(&self, out: &mut Self) -> Result<(), SaveError> {
        use crate::generation::SaveIo;
        let src = self.gens.as_ref().expect("代文件布局");
        let mut store = GenStore::open(DirIo::new(&out.dir)?)?;
        let mut tx = store.begin_commit();
        tx.set_meta(out.meta.to_text().into_bytes());
        if let Some(m) = src.store.manifest() {
            for r in m.regions.keys() {
                if let Some(b) = src.store.read_region(*r)? {
                    tx.put_region(*r, b);
                }
            }
            for d in m.domains.keys() {
                if let Some(b) = src.store.read_domain(d)? {
                    tx.put_domain(d, b);
                }
            }
            // 额外维度：声明（含空维度）、区域和状态域都要带走。
            for dim in &m.dims {
                tx.declare_dim(dim);
            }
            for (dim, r) in m.dim_regions.keys() {
                if let Some(b) = src.store.read_region_in(dim, *r)? {
                    tx.put_region_in(dim, *r, b);
                }
            }
            for (dim, d) in m.dim_domains.keys() {
                if let Some(b) = src.store.read_domain_in(dim, d)? {
                    tx.put_domain_in(dim, d, b);
                }
            }
        }
        tx.commit(0)?;
        crate::backup::write_atomic(&out.dir.join("world.txt"), crate::gens::STUB.as_bytes())?;
        DirIo::new(&out.dir)?.fsync_dir()?;
        out.gens = Some(crate::gens::Gens {
            store,
            batch: None,
            scrub: None,
            scrub_reported: false,
        });
        Ok(())
    }
}
