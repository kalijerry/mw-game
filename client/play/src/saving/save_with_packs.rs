//! 从 `saving` 拆出：`save_with_packs`。

use super::*;

impl Saving {
    /// 写入仍在世界里的改动区块和玩家位置，并落盘。`extra` 趁同一次落盘写别的状态，
    /// 返回错误时等待整批重试，同时保留脏区块。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn save_with_packs(
        &mut self,
        modified: Vec<(ChunkPos, Chunk)>,
        feet: DVec3,
        motion: Option<&PlayerMotionSave>,
        respawn: Option<DVec3>,
        respawn_bed: Option<BlockPos>,
        packs: Option<PackSnapshot<'_>>,
        extra: impl FnOnce(&mut DirStore) -> Vec<String>,
    ) -> Result<(), String> {
        self.since = 0.;
        let result = self.source.with_store(|s| {
            s.begin_batch();
            modified.iter().for_each(|(p, c)| s.put(*p, c));
            let problems = extra(s);
            if !problems.is_empty() {
                s.abort_batch();
                return Err(format!("存档状态没写成：{}", problems.join("、")));
            }
            let res = s
                .update_meta(|m| {
                    crate::saving_packs::update_player_meta(m, feet, motion, packs);
                    respawn::write(m, respawn, respawn_bed);
                })
                .and_then(|()| s.flush());
            if res.is_err() {
                s.abort_batch();
            }
            res.map_err(|e| e.to_string())
        });
        self.retry_snapshot = result.is_err();
        result
    }
}
