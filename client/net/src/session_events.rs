//! 会话与主线程之间按交付顺序同步区块和入场进度。

use super::{NetSession, SessionEvent, WorkerMsg};
use mw_world::ChunkPos;
use std::sync::atomic::Ordering;

impl NetSession {
    /// 同步客户端当前已加载区块集合，供后台轮询增量更新。
    pub fn set_loaded_chunks(&self, chunks: Vec<ChunkPos>) {
        let ack_seq = self.chunk_update_seq.load(Ordering::Relaxed);
        let serial = self.spawn_serial.load(Ordering::Relaxed);
        let _ = self.cmd_tx.send(WorkerMsg::SetLoadedChunks {
            chunks,
            ack_seq,
            serial,
        });
    }

    /// 非阻塞排空当前所有已到达的联机事件。
    pub fn poll_events(&self) -> Vec<SessionEvent> {
        self.poll_limit(usize::MAX)
    }

    /// 画面和加载页每帧取一批事件。上限与同时在途的四批新区块相当。
    /// 余下的事件留在原通道里，保留撤销、入场和新区块的顺序，下一帧取出时才确认。
    pub fn poll_frame_events(&self) -> Vec<SessionEvent> {
        self.poll_limit(4 * mw_network::sync::MAX_BATCH)
    }

    fn poll_limit(&self, limit: usize) -> Vec<SessionEvent> {
        let Ok(rx) = self.event_rx.lock() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for mut ev in rx.try_iter().take(limit) {
            self.track_walk(&mut ev);
            self.note_delivered(&ev);
            match &ev {
                SessionEvent::Spawn { .. } => {
                    self.spawn_serial.fetch_add(1, Ordering::Relaxed);
                }
                SessionEvent::ChunkUpdated { .. } => {
                    self.chunk_update_seq.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
            out.push(ev);
        }
        out
    }
}
