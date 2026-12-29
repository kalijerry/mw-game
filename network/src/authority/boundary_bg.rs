//! 后台存档：状态在模拟线程上取，写盘在单独的线程上做，期间世界照常推进。
//!
//! 同一时刻至多一个。写完后写盘线程往控制队列投一条 [`SimRequest::SaveWritten`]，
//! 由模拟线程登记结果；同步存档、备份和停服先等它写完。

use super::boundary::{self, Marks, Reused};
use super::queue::Queue;
use super::state::{AuthorityState, SimRequest};
use anyhow::{anyhow, Result};
use mw_save::DirStore;
use mw_world::BlockRegistry;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;

/// 写完后的结果从这里收到。
pub(super) type Outcome = mpsc::Receiver<Result<()>>;

/// 正在写盘的那一次存档。
#[derive(Default)]
pub(super) struct Saving {
    serial: u64,
    pending: Option<Pending>,
}

struct Pending {
    serial: u64,
    writer: JoinHandle<(Result<()>, Option<Reused>)>,
    marks: Marks,
    done: mpsc::Sender<Result<()>>,
}

/// 已在模拟线程完成快照、留待后台写盘线程编码并分页写入的容器状态。
pub(super) struct DeferredChests {
    pub(super) containers: mw_mod_containers::Containers,
    pub(super) kinds: Vec<u8>,
    pub(super) furnace_xp: Vec<u8>,
    pub(super) jukebox: Option<Vec<u8>>,
    pub(super) rev: u64,
    pub(super) pages: mw_save::paged::PageLedger,
}

impl DeferredChests {
    /// 在写盘线程编码熔炉、容器、锁、弃置记录并写入分页批次，成功时交回页账本。
    pub(super) fn write(
        mut self,
        store: &mut dyn mw_save::StateStore,
    ) -> Result<mw_save::paged::PageLedger> {
        let Ok(chests) = self.containers.encode_records() else {
            anyhow::bail!("容器无法编码，保持脏状态");
        };
        let furnaces = self
            .containers
            .encode_furnaces()
            .map_err(|e| anyhow!("熔炉无法编码，保持脏状态：{e}"))?;
        store.write_state(super::chests_furnace::FURNACES_STATE, &furnaces)?;
        store.write_state(super::chests_furnace::KINDS_STATE, &self.kinds)?;
        store.write_state(super::chests_furnace::XP_STATE, &self.furnace_xp)?;
        if let Some(bytes) = &self.jukebox {
            store.write_state(super::chests::jukebox::DOMAIN, bytes)?;
        }
        let records = self
            .containers
            .disposals
            .encode()
            .map_err(anyhow::Error::msg)?;
        store.write_state(mw_mod_containers::disposal::DISPOSAL_STATE, &records)?;
        let locks = self.containers.locks.encode().map_err(|e| anyhow!(e))?;
        store.write_state(mw_mod_containers::LOCKS_STATE, &locks)?;
        let chests: Vec<_> = chests
            .into_iter()
            .map(|([x, y, z], bytes)| (mw_world::BlockPos::new(x, y, z), bytes))
            .collect();
        mw_save::paged_entries::write_records(
            store,
            super::chests::CHESTS_STATE,
            mw_mod_containers::VERSION,
            &chests,
            &mut self.pages,
        )?;
        store.write_state(super::chests::CHESTS_REV_STATE, &self.rev.to_le_bytes())?;
        Ok(self.pages)
    }
}

/// 复用已校验且代数未变的代文件存储，否则按常规路径重新打开。
pub(super) fn open_or_reuse_store(
    st: &mut AuthorityState,
    dir: &Path,
    reg: &dyn BlockRegistry,
) -> Result<DirStore> {
    if let Some((saved_dir, store)) = st.storage.store.take() {
        if saved_dir == dir && store.matches_dir_generation(dir) {
            return Ok(store);
        }
    }
    Ok(DirStore::open(dir, reg)?)
}

/// 发起后台存档的请求。
pub(super) struct Request {
    pub(super) dir: PathBuf,
    pub(super) queue: Arc<Queue>,
    pub(super) reply: mpsc::Sender<Result<Option<Outcome>>>,
}

impl Request {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let _ = self.reply.send(start(st, self.dir, self.queue));
    }
}

/// 上一次还没写完，或者还有世界通知没送达，就什么都不做，返回 `None`。
fn start(st: &mut AuthorityState, dir: PathBuf, queue: Arc<Queue>) -> Result<Option<Outcome>> {
    if st.storage.saving.pending.is_some() || boundary::awaiting(st) {
        return Ok(None);
    }
    let (batch, marks) = boundary::stage(st, &dir)?;
    st.storage.saving.serial += 1;
    let serial = st.storage.saving.serial;
    let spawned = std::thread::Builder::new()
        .name("mw-save".into())
        .spawn(move || {
            let res = batch.write();
            queue.control(SimRequest::SaveWritten(serial));
            res
        });
    let writer = match spawned {
        Ok(writer) => writer,
        Err(e) => {
            return boundary::settle(st, marks, Err(anyhow!("save thread: {e}")), None)
                .map(|()| None)
        }
    };
    let (done, outcome) = mpsc::channel();
    st.storage.saving.pending = Some(Pending {
        serial,
        writer,
        marks,
        done,
    });
    Ok(Some(outcome))
}

/// 第 `serial` 次写完了。已经被 [`finish`] 收走的不再管。
pub(super) fn written(st: &mut AuthorityState, serial: u64) {
    if (st.storage.saving.pending.as_ref()).is_some_and(|p| p.serial == serial) {
        finish(st);
    }
}

/// 有正在写的就等它写完并登记结果。
pub(super) fn finish(st: &mut AuthorityState) {
    let Some(p) = st.storage.saving.pending.take() else {
        return;
    };
    let (res, reused) = p
        .writer
        .join()
        .unwrap_or_else(|_| (Err(anyhow!("save thread panicked")), None));
    let _ = p.done.send(boundary::settle(st, p.marks, res, reused));
}

#[cfg(test)]
mod tests;
