//! 从已选定的一代读取区块，直接在游程中筛选，避免解码后缓存整张地图。
use crate::{generation, region, DirStore};
use mw_world::{BlockId, ChunkPos, AIR, CHUNK_VOLUME};
use std::sync::OnceLock;

impl DirStore {
    /// 只读主世界按区域和区块顺序查找含目标方块的存档区块。
    /// 仅用于首次恢复派生索引。未支持的布局或异常数据返回 None，调用方须走常规读取路径。
    pub fn scan_saved_blocks(&self, matches: impl Fn(BlockId) -> bool) -> Option<Vec<ChunkPos>> {
        if !self.readonly
            || self.city.is_some()
            || self.dim_scope().is_some()
            || self.bg.is_some()
            || !self.dirty.is_empty()
            || !self.staged.is_empty()
        {
            return None;
        }
        let store = &self.gens.as_ref()?.store;
        let regions: Vec<_> = store.manifest()?.regions.keys().copied().collect();
        if regions.is_empty() {
            return Some(Vec::new());
        }
        // 只在调用线程访问玩法对象。工作线程共享只读的存档编号查找表。
        let ids: Vec<_> = (0..self.meta.names.names().len())
            .map(|n| matches(self.remap.apply(BlockId(n as u32))))
            .collect();
        let missing = matches(AIR);
        let scan = |group: &[region::RegionPos]| {
            let mut found = Vec::new();
            for &key in group {
                let entries = store.read_region_entries(key).ok()??;
                for (pos, bytes) in entries {
                    if region::region_of(pos) != key {
                        return None;
                    }
                    if matches_runs(&bytes, &ids, missing)? {
                        found.push(pos);
                    }
                }
            }
            Some(found)
        };
        let count = regions.len().div_ceil(32).min(8);
        let batches: Vec<_> = regions
            .chunks(regions.len().div_ceil(count))
            .map(|part| (part, OnceLock::new()))
            .collect();
        generation::schedule_scan(batches.len(), &|i| {
            if let Some((part, result)) = batches.get(i) {
                result.get_or_init(|| scan(part));
            }
        });
        let mut found = Vec::new();
        for (part, result) in batches {
            found.extend(result.into_inner().unwrap_or_else(|| scan(part))?);
        }
        Some(found)
    }
}

// 与 decode_chunk 的游程布局一致。命中后继续验证后续游程和总格数。
fn matches_runs(bytes: &[u8], ids: &[bool], missing: bool) -> Option<bool> {
    let mut count = 0;
    let mut hit = false;
    let mut runs = bytes.chunks_exact(6);
    for run in &mut runs {
        let len = usize::from(u16::from_le_bytes([run[0], run[1]]));
        if len == 0 || count + len > CHUNK_VOLUME {
            return None;
        }
        count += len;
        let id = u32::from_le_bytes([run[2], run[3], run[4], run[5]]) as usize;
        hit |= *ids.get(id).unwrap_or(&missing);
    }
    (runs.remainder().is_empty() && count == CHUNK_VOLUME).then_some(hit)
}
