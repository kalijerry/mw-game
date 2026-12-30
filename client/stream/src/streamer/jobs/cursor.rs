//! 按视野、观察点和加载票派发生成任务，沿用同一批在途名额。

use super::*;
use crate::streamer::depth::Kind;

impl ChunkStreamer {
    /// 生成任务的在途上限。
    pub(in crate::streamer) fn max_generating(&self) -> usize {
        let (threads, base) = (self.cfg.threads, self.cfg.max_generating);
        // 区块要等宿主送来时，任务只是报个坐标，耗时说明不了什么。收请求的一方自己去重、
        // 由近到远挑，这里报少了它就凑不满一批，每帧至多到这么多块，铺世界就卡在帧率上；
        // 报多了主线程每帧白跑，所以封顶。
        if self.source.deferred() {
            (base * super::depth::MOST).min(base.max(DEFERRED_MOST))
        } else {
            self.depth.limit(Kind::Generate, threads, base)
        }
    }

    /// 沿缓存的预排序偏移表推进游标并批量派发生成任务，保证玩家静止时加载不中断。
    pub(in crate::streamer) fn request_generation_cursor(&mut self) {
        self.refresh_load_offsets();
        let limit = self.max_generating();
        let mut batch = Vec::new();
        let flying = self.lead != [0; 3];
        if flying {
            let protected = self.offset_cache.protected_prefix();
            self.request_view_offsets(protected, limit, &mut batch);
            self.pool
                .submit_boxed_batch(crate::pool::Priority::Normal, std::mem::take(&mut batch));
        }
        self.request_watched();
        if self.load_cursor == 0 && self.generating.len() < limit {
            self.load_cursor = self.covered_prefix();
        }
        if flying
            && self.generating.len() < limit
            && self.load_cursor < self.load_offsets.len()
            && self.offset_cache.sweep_due()
        {
            self.request_sweep(&mut batch);
        }
        self.request_view_offsets(self.load_offsets.len(), limit, &mut batch);
        self.pool
            .submit_boxed_batch(crate::pool::Priority::Normal, batch);
        self.request_ticketed();
    }

    fn request_view_offsets(
        &mut self,
        end: usize,
        limit: usize,
        batch: &mut Vec<crate::pool::Job>,
    ) {
        while self.generating.len() < limit && self.load_cursor < end {
            let offset = self.load_offsets[self.load_cursor];
            self.load_cursor += 1;
            if let Some(job) = self.prepare_chunk_job(self.center.offset(offset)) {
                batch.push(job);
            }
        }
    }

    fn request_sweep(&mut self, batch: &mut Vec<crate::pool::Job>) {
        let before = self.generating.len();
        for _ in 0..motion::SWEEP_SCAN.min(self.load_offsets.len()) {
            let offset = self.offset_cache.next_sweep();
            if let Some(job) = self.prepare_chunk_job(self.center.offset(offset)) {
                batch.push(job);
            }
            if self.generating.len() > before {
                break;
            }
        }
    }
}
