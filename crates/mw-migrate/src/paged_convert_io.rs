//! 整域与分页域在独立副本上的双向转换辅助：目录检查、桩版本写入与副本复制。

use crate::MigrateError;
use mw_save::generation::{DirIo, GenStore, SaveIo, MAIN_DIM};
use mw_save::paged::PAGE_PREFIX;
use mw_save::{SaveError, StateStore, GENERATIONAL_STUB};
use std::collections::BTreeMap;
use std::path::Path;

const STUB_DIMS: &str = "mw-world-save 3\nlayout manifest\n";

pub(super) struct CopyStore {
    pub(super) data: BTreeMap<String, Vec<u8>>,
}

impl StateStore for CopyStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.data.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.data.insert(domain.to_string(), bytes.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.data.remove(domain);
        Ok(())
    }
    fn immutable_generations(&self) -> bool {
        true
    }
}

pub(super) fn check_dirs(src_dir: &Path, dst_dir: &Path) -> Result<(), MigrateError> {
    if src_dir == dst_dir {
        return Err(MigrateError::BadOutput);
    }
    if dst_dir.join("world.txt").exists() {
        return Err(MigrateError::Save(SaveError::Corrupt(
            "目标目录已存在存档，拒绝覆盖".into(),
        )));
    }
    std::fs::create_dir_all(dst_dir).map_err(SaveError::from)?;
    Ok(())
}

pub(super) fn write_stub(dst_dir: &Path, has_dims: bool) -> Result<(), MigrateError> {
    let stub = dst_dir.join("world.txt");
    let tmp = dst_dir.join(".tmp-world-stub");
    let content = if has_dims {
        STUB_DIMS
    } else {
        GENERATIONAL_STUB
    };
    let mut f = std::fs::File::create(&tmp).map_err(SaveError::from)?;
    std::io::Write::write_all(&mut f, content.as_bytes()).map_err(SaveError::from)?;
    f.sync_all().map_err(SaveError::from)?;
    drop(f);
    std::fs::rename(&tmp, &stub).map_err(SaveError::from)?;
    Ok(())
}

pub(super) fn populate_copy(
    src_dir: &Path,
    src: &GenStore<DirIo>,
    dst: &mut GenStore<DirIo>,
    skip_dim: &str,
    skip_domain: &str,
    skip_pages: bool,
    extra_puts: Vec<(String, String, Vec<u8>)>,
) -> Result<(u64, usize, usize, bool), MigrateError> {
    let m = src
        .manifest()
        .ok_or_else(|| SaveError::Corrupt("源存档缺少清单".into()))?;
    let src_io = DirIo::open_readonly(src_dir)?;
    let pfx = format!("{PAGE_PREFIX}{skip_domain}--");
    let is_skip = |dim: &str, name: &str| {
        dim == skip_dim && (name == skip_domain || (skip_pages && name.starts_with(&pfx)))
    };
    let mut tx = dst.begin_commit();
    tx.set_meta(src_io.read(&m.meta.name)?);
    for d in &m.dims {
        tx.declare_dim(d);
    }
    let mut preserved_regions = 0usize;
    for (&pos, f) in &m.regions {
        tx.put_region(pos, src_io.read(&f.name)?);
        preserved_regions += 1;
    }
    for (&pos, ds) in &m.region_deltas {
        for f in ds {
            tx.put_region_delta(pos, src_io.read(&f.name)?);
            preserved_regions += 1;
        }
    }
    for ((dim, pos), f) in &m.dim_regions {
        tx.put_region_in(dim, *pos, src_io.read(&f.name)?);
        preserved_regions += 1;
    }
    for ((dim, pos), ds) in &m.dim_region_deltas {
        for f in ds {
            tx.put_region_delta_in(dim, *pos, src_io.read(&f.name)?);
            preserved_regions += 1;
        }
    }
    let mut preserved_domains = 0usize;
    for (name, f) in &m.domains {
        if !is_skip(MAIN_DIM, name) {
            tx.put_domain(name, src_io.read(&f.name)?);
            preserved_domains += 1;
        }
    }
    for ((dim, name), f) in &m.dim_domains {
        if !is_skip(dim, name) {
            tx.put_domain_in(dim, name, src_io.read(&f.name)?);
            preserved_domains += 1;
        }
    }
    for (dim, name, bytes) in extra_puts {
        tx.put_domain_in(&dim, &name, bytes);
    }
    let has_dims = !m.dims.is_empty();
    let target_gen = tx.commit(m.time_ms)?;
    Ok((target_gen, preserved_domains, preserved_regions, has_dims))
}
