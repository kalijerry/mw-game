//! 服务端停留留存接线：复用 `mw_world::DwellTracker`，按固定刻整数毫秒推进。
//!
//! 留存区块仅写入 `dirty_chunks`（受淘汰保护并在安全边界落盘），
//! 不调用带 `reconcile_frequency_chunk` / `publish_dirty` / `chunk_revs` 副作用的 `mark_chunk_dirty`。

use super::AuthorityState;
use mw_coord::{coord, Coord};
use mw_world::{ChunkPos, CHUNK_SIZE};

fn chunk_of_feet(feet: [f64; 3]) -> Option<ChunkPos> {
    if !feet.iter().all(|v| v.is_finite()) {
        return None;
    }
    let [x, y, z] = feet.map(|v| (v.floor() as Coord).div_euclid(coord(CHUNK_SIZE)));
    Some(ChunkPos::new(x, y, z))
}

impl AuthorityState {
    /// 按当前维度在线玩家位置推进一步停留留存计时（毫秒）。
    pub(in crate::authority) fn step_dwell(&mut self, dt_ms: u64) {
        if dt_ms == 0 || self.route.dwell.threshold_ms() == 0 {
            return;
        }
        let cur = self.route.cur_dim.clone();
        let centers: Vec<ChunkPos> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == cur)
            .filter_map(|(_, feet)| chunk_of_feet(feet))
            .collect();
        self.step_dwell_with(&centers, dt_ms);
    }

    /// 使用给定玩家所在区块列表推进当前维度的停留留存计时（毫秒）。
    /// 同一增量内多名玩家覆盖同一区块只累计一次；新留存区块仅加入 `dirty_chunks`。
    pub(in crate::authority) fn step_dwell_with(&mut self, centers: &[ChunkPos], dt_ms: u64) {
        if dt_ms == 0 || self.route.dwell.threshold_ms() == 0 || centers.is_empty() {
            return;
        }
        let newly = {
            let pubs = self.dim.publications.read().unwrap();
            self.route
                .dwell
                .advance_loaded(self.route.cur_dim.as_str(), centers, dt_ms, |p| {
                    pubs.contains_key(&p)
                })
        };
        for pos in newly {
            self.dirty_chunks.insert(pos);
        }
    }
}
