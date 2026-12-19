//! `DirStore` 的代文件布局：新建、打开、提交。旧布局的存档不经过这里。
//!
//! 本片只提供能力：生产代码仍新建旧布局世界，调用方迁移完成后才切换默认（见
//! `docs/design/foundation/save-pipeline.md` 第 9 节）。代文件世界目前不支持 `fork_terrain`。

use crate::error::SaveError;
use crate::generation::{DirIo, GenStore, Pos3, ScrubHandle, ScrubState};
use crate::meta::WorldMeta;
use crate::region::{self, RegionPos};
use crate::store::DirStore;
use mw_world::{BlockRegistry, NameTable};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// `world.txt` 桩的全文：版本 2，旧程序按“版本过新”拒绝，不会把新档当旧档读写。
pub const STUB: &str = "mw-world-save 2\nlayout manifest\n";

/// 一次存档批次里缓冲的内容：状态域与元数据，`flush` 时合成一代。
#[derive(Default)]
pub(crate) struct Batch {
    pub(crate) domains: BTreeMap<String, Vec<u8>>,
    pub(crate) removed: BTreeSet<String>,
    pub(crate) meta: bool,
}

/// 代文件布局的状态。
pub(crate) struct Gens {
    pub(crate) store: GenStore<DirIo>,
    pub(crate) batch: Option<Batch>,
    pub(crate) scrub: Option<ScrubHandle>,
    pub(crate) scrub_reported: bool,
}

/// 文本是否是代文件布局的 `world.txt` 桩。
pub fn is_stub(text: &str) -> bool {
    text == STUB
}

fn pos3(r: RegionPos) -> Pos3 {
    r
}

impl DirStore {
    /// 新建代文件布局的世界：先提交第 1 代，再写 `world.txt` 桩。目录里已有存档时报错。
    pub fn create_generational(
        dir: impl AsRef<Path>,
        registry: &dyn BlockRegistry,
        meta: WorldMeta,
    ) -> Result<Self, SaveError> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir)?;
        if dir.join("world.txt").exists() {
            return Err(SaveError::Corrupt("目录里已有存档".into()));
        }
        let mut store = GenStore::open(DirIo::new(dir)?)?;
        let mut meta = meta;
        meta.names = NameTable::default();
        let mut out = Self::new(dir.to_path_buf(), registry, meta);
        out.remap = out.meta.names.remap_to(registry);
        let text = out.meta().to_text();
        let mut tx = store.begin_commit();
        tx.set_meta(text.into_bytes());
        tx.commit(0)?;
        crate::backup::write_atomic(&dir.join("world.txt"), STUB.as_bytes())?;
        out.gens = Some(Gens {
            store,
            batch: None,
            scrub: None,
            scrub_reported: false,
        });
        Ok(out)
    }

    /// 非阻塞轮询开档后台区域巡检：通过则解除 `N-1` 钉住，失败则保留 `N-1` 并上报问题。
    pub fn poll_scrub(&mut self) -> ScrubState {
        let Some(g) = self.gens.as_mut() else {
            return ScrubState::Passed;
        };
        let state = g
            .scrub
            .as_mut()
            .map_or(ScrubState::Passed, ScrubHandle::poll);
        match &state {
            ScrubState::Passed => {
                g.store.release_pin();
                g.scrub = None;
            }
            ScrubState::Failed(errs) if !g.scrub_reported => {
                g.scrub_reported = true;
                for e in errs {
                    eprintln!("{e}");
                    self.problems.push(e.clone());
                }
            }
            _ => {}
        }
        state
    }

    /// 阻塞等待开档后台区域巡检完成并应用钉住/上报策略。
    pub fn wait_scrub(&mut self) -> ScrubState {
        if let Some(s) = self.gens.as_mut().and_then(|g| g.scrub.as_mut()) {
            let _ = s.wait();
        }
        self.poll_scrub()
    }

    /// 当前因后台巡检而钉住的初始 `N-1` 代号；未钉住或已解除时为 `None`。
    pub fn pinned_generation(&self) -> Option<u64> {
        self.gens.as_ref().and_then(|g| g.store.pinned_gen())
    }

    /// 按代文件布局打开已有存档，只认最大的完整一代。
    pub(crate) fn open_generational_with(
        dir: &Path,
        registry: &dyn BlockRegistry,
        readonly: bool,
    ) -> Result<Self, SaveError> {
        let io = if readonly {
            DirIo::open_readonly(dir)?
        } else {
            DirIo::new(dir)?
        };
        let mut store = GenStore::open(io)?;
        let scrub = if !readonly && store.pinned_gen().is_none() {
            if let Some(m) = store
                .manifest()
                .filter(|m| !m.regions.is_empty() || !m.dim_regions.is_empty())
                .cloned()
            {
                if store.pin_prev().is_some() {
                    Some(ScrubHandle::spawn(DirIo::open_readonly(dir)?, m))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let bytes = store
            .read_meta()?
            .ok_or_else(|| SaveError::Corrupt("代文件存档没有元数据".into()))?;
        let text =
            String::from_utf8(bytes).map_err(|_| SaveError::Corrupt("元数据不是文本".into()))?;
        let meta = WorldMeta::from_text(&text)?;
        let mut out = Self::new(dir.to_path_buf(), registry, meta);
        out.problems.extend(store.problems().iter().cloned());
        out.gens = Some(Gens {
            store,
            batch: None,
            scrub,
            scrub_reported: false,
        });
        out.readonly = readonly;
        Ok(out)
    }

    /// 是否是代文件布局。
    pub fn is_generational(&self) -> bool {
        self.gens.is_some()
    }

    /// 当前代号；旧布局为 `None`。
    pub fn generation(&self) -> Option<u64> {
        self.gens.as_ref().map(|g| g.store.generation())
    }

    /// 开始一个批次：之后的 `write_state` 和 `update_meta` 只缓冲，到 [`ChunkStore::flush`]
    /// 才和脏区块一起合成一代。旧布局下不起作用。
    ///
    /// [`ChunkStore::flush`]: crate::ChunkStore::flush
    pub fn begin_batch(&mut self) {
        if let Some(g) = self.gens.as_mut() {
            g.batch.get_or_insert_with(Batch::default);
        }
    }

    /// 丢弃尚未提交的批次缓冲（例如事务失败后的清理）。旧布局下不起作用。
    pub fn discard_batch(&mut self) {
        if let Some(g) = self.gens.as_mut() {
            g.batch = None;
        }
    }

    pub(crate) fn gen_has_state(&self, domain: &str) -> Result<bool, SaveError> {
        let Some(g) = &self.gens else {
            return Ok(false);
        };
        if let Some(b) = &g.batch {
            if b.domains.contains_key(domain) {
                return Ok(true);
            }
            if b.removed.contains(domain) {
                return Ok(false);
            }
        }
        Ok(g.store
            .manifest()
            .is_some_and(|m| m.domains.contains_key(domain)))
    }

    /// 读代文件布局下一个区域的字节（已校验）。
    pub(crate) fn gen_region_bytes(&self, r: RegionPos) -> Result<Option<Vec<u8>>, SaveError> {
        match &self.gens {
            Some(g) => g.store.read_region(pos3(r)),
            None => Ok(None),
        }
    }

    pub(crate) fn gen_read_state(&self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        let Some(g) = &self.gens else { return Ok(None) };
        if let Some(b) = g.batch.as_ref().and_then(|b| b.domains.get(domain)) {
            return Ok(Some(b.clone()));
        }
        g.store.read_domain(domain)
    }

    pub(crate) fn gen_write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let _ = self.poll_scrub();
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.removed.remove(domain);
            b.domains.insert(domain.to_string(), bytes.to_vec());
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        tx.put_domain(domain, bytes.to_vec());
        tx.commit(0).map(|_| ())
    }

    pub(crate) fn gen_remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let _ = self.poll_scrub();
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.domains.remove(domain);
            b.removed.insert(domain.to_string());
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        tx.remove_domain(domain);
        tx.commit(0).map(|_| ())
    }

    /// 改了元数据：批次里只做标记，批次外立即提交一代。
    pub(crate) fn gen_meta_changed(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let _ = self.poll_scrub();
        let text = self.meta().to_text();
        let g = self.gens.as_mut().expect("代文件布局");
        if let Some(b) = g.batch.as_mut() {
            b.meta = true;
            return Ok(());
        }
        let mut tx = g.store.begin_commit();
        tx.set_meta(text.into_bytes());
        tx.commit(0).map(|_| ())
    }

    /// 把脏区域、缓冲的域和元数据合成一代提交。
    pub(crate) fn gen_flush(&mut self) -> Result<(), SaveError> {
        self.ensure_writable()?;
        let _ = self.poll_scrub();
        let dirty: Vec<RegionPos> = self.dirty.iter().copied().collect();
        let mut regions = Vec::new();
        for r in dirty {
            let entries = self.ensure_region(r)?;
            regions.push((r, region::encode(entries)));
        }
        let meta_text = self.meta().to_text();
        let g = self.gens.as_mut().expect("代文件布局");
        let batch = g.batch.take().unwrap_or_default();
        let mut tx = g.store.begin_commit();
        // 名称表可能在打开时追加了新方块名，元数据每次一起提交，保证引用它们的区域不会先于它落盘。
        tx.set_meta(meta_text.into_bytes());
        for (r, bytes) in regions {
            tx.put_region(pos3(r), bytes);
        }
        for d in &batch.removed {
            tx.remove_domain(d);
        }
        for (d, bytes) in batch.domains {
            tx.put_domain(&d, bytes);
        }
        tx.commit(0)?;
        self.dirty.clear();
        Ok(())
    }
}
