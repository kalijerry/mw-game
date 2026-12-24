//! 从 `store` 拆出：`commit_batch`、`persist_meta`、`ensure_region`。

use super::*;

impl DirStore {
    /// 仅把当前批次缓冲的状态域与元数据提交为新一代，不刷写或清空脏区块集合。
    /// 没有开启批次、批次为空或处于旧布局时什么也不做。
    pub fn commit_batch(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        if self.bg.is_some() {
            return self.bg_flush();
        }
        let meta_text = self
            .gens
            .as_ref()
            .and_then(|g| g.batch.as_ref())
            .is_some_and(|b| b.meta)
            .then(|| self.meta.to_text());
        let Some(g) = self.gens.as_mut() else {
            return Ok(());
        };
        let Some(batch) = g.batch.take() else {
            return Ok(());
        };
        if meta_text.is_none()
            && batch.domains.is_empty()
            && batch.removed.is_empty()
            && batch.dim_domains.is_empty()
            && batch.dim_removed.is_empty()
        {
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        if let Some(text) = meta_text {
            tx.set_meta(text.into_bytes());
        }
        for d in &batch.removed {
            tx.remove_domain(d);
        }
        for (d, bytes) in &batch.domains {
            tx.put_domain(d, bytes.clone());
        }
        for (d, n) in &batch.dim_removed {
            tx.remove_domain_in(d, n);
        }
        for ((d, n), bytes) in &batch.dim_domains {
            tx.put_domain_in(d, n, bytes.clone());
        }
        if let Err(e) = tx.commit(0) {
            g.batch = Some(batch);
            return Err(e);
        }
        Ok(())
    }

    pub(crate) fn persist_meta(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let text = self.meta.to_text();
        if self.gens.is_some() {
            self.meta_disk = Some(text);
            return self.gen_meta_changed();
        }
        crate::backup::write_atomic(&self.dir.join("world.txt"), text.as_bytes())?;
        self.meta_disk = Some(text);
        Ok(())
    }

    pub(crate) fn ensure_region(&mut self, r: RegionPos) -> Result<&mut Entries, SaveError> {
        match self.regions.entry(r) {
            Entry::Occupied(e) => Ok(e.into_mut()),
            Entry::Vacant(slot) if self.gens.is_some() => {
                let mut entries = self
                    .gens
                    .as_ref()
                    .map(|g| g.store.read_region_entries(r))
                    .transpose()?
                    .flatten()
                    .unwrap_or_default();
                if let Some(staged) = self.staged.remove(&r) {
                    entries.extend(staged);
                }
                Ok(slot.insert(entries))
            }
            Entry::Vacant(slot) => {
                let path = self.dir.join(region::file_name(r));
                let mut entries = match fs::read(&path) {
                    Ok(bytes) => region::decode(&bytes).unwrap_or_else(|e| {
                        self.problems.push(format!("{}：{e}", region::file_name(r)));
                        if !self.readonly {
                            let _ = fs::rename(&path, path.with_extension("corrupt"));
                        }
                        Entries::new()
                    }),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Entries::new(),
                    Err(e) => return Err(e.into()),
                };
                if let Some(staged) = self.staged.remove(&r) {
                    entries.extend(staged);
                }
                Ok(slot.insert(entries))
            }
        }
    }
}
