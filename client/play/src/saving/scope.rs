//! 额外维度的存档视图与区块来源：同一个存储、同一把锁、同一份清单，读写落在维度命名空间。

use super::Saving;
use mw_save::{ChunkStore, SaveError};
use mw_world::{Chunk, ChunkPos};

impl Saving {
    /// 同 [`Self::evicted`]，被卸载的区块属于 `slug` 维度（`None` 是主维度）。
    pub(crate) fn evicted_in(
        &self,
        slug: Option<&str>,
        list: Vec<(ChunkPos, Chunk)>,
    ) -> Result<(), SaveError> {
        let Some(slug) = slug else {
            return self.evicted(list);
        };
        if list.is_empty() {
            return Ok(());
        }
        self.source.with_store(|s| {
            s.in_dimension(slug, |s| list.iter().for_each(|(p, c)| s.put(*p, c)));
            if self.retry_snapshot {
                return Ok(());
            }
            s.flush()
        })
    }
}
