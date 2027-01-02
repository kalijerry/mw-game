//! 向附近客户端提供即将到期的引信列表，并限制数量与扫描量。

use super::BlastHost;
use crate::authority::state::AuthorityState;
use mw_mod_blast::Pos;
use mw_world::{ChunkPos, Coord};
use std::collections::BTreeMap;

/// 每个点火组最多扫描这么多条最先到期的引信，避免成千上万个炸药时每拍扫满全表。
const MAX_SCAN_PER_GROUP: usize = 4096;

/// 把所有点火组里最先到期、位于可见范围且通过 `allow` 校验的引信收出来，最多返回 `limit` 条。
pub(in crate::authority) fn pick_fuses<I, G>(
    groups: I,
    center: ChunkPos,
    radius: [i64; 2],
    limit: usize,
    mut allow: impl FnMut(ChunkPos) -> bool,
) -> Vec<(Pos, u64)>
where
    I: IntoIterator<Item = G>,
    G: IntoIterator<Item = (Pos, u64)>,
{
    if limit == 0 {
        return Vec::new();
    }
    let [h, v] = radius;
    let near = |a: Coord, b: Coord, r: i64| (a - b).abs() <= r;
    let mut allowed: BTreeMap<ChunkPos, bool> = BTreeMap::new();
    let mut out = Vec::new();
    for group in groups {
        let mut kept = 0;
        for (pos, left_ms) in group.into_iter().take(MAX_SCAN_PER_GROUP) {
            let chunk = ChunkPos::new(
                pos[0].div_euclid(16),
                pos[1].div_euclid(16),
                pos[2].div_euclid(16),
            );
            if !near(chunk.x, center.x, h)
                || !near(chunk.z, center.z, h)
                || !near(chunk.y, center.y, v)
            {
                continue;
            }
            let ok = *allowed.entry(chunk).or_insert_with(|| allow(chunk));
            if !ok {
                continue;
            }
            out.push((pos, left_ms));
            kept += 1;
            if kept >= limit {
                break;
            }
        }
    }
    out.sort_unstable_by_key(|&(pos, left_ms)| (left_ms, pos));
    out.truncate(limit);
    out
}

impl BlastHost {
    /// 没有点着的炸药或正在传播的波时返回真，用于快速跳过引信查询。
    pub(in crate::authority::wildlife) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// 取出当前维度里位于 `center` 视距 `radius`（`[水平, 垂直]`）内、最先到期的最多 `limit` 根引信。
    pub(super) fn soonest_fuses(
        &self,
        center: ChunkPos,
        radius: [i64; 2],
        limit: usize,
        allow: impl FnMut(ChunkPos) -> bool,
    ) -> Vec<(Pos, u64)> {
        let groups = self.groups.values().map(|g| g.state.soonest());
        pick_fuses(groups, center, radius, limit, allow)
    }
}

impl AuthorityState {
    /// 当前维度没有点着的炸药或正在传播的波时返回真。
    pub(in crate::authority) fn blast_empty(&self) -> bool {
        self.wildlife.blast.is_empty()
    }

    /// 取出当前维度里位于 `center` 视距 `radius` 内、通过 `ticket` 鉴权且最先到期的最多 `limit` 根引信。
    pub(in crate::authority) fn soonest_fuses(
        &self,
        ticket: &[u8; 32],
        center: ChunkPos,
        radius: [i64; 2],
        limit: usize,
    ) -> Vec<(Pos, u64)> {
        let grants = &self.grants;
        self.wildlife
            .blast
            .soonest_fuses(center, radius, limit, |pos| {
                grants.authorize(ticket, pos).is_some()
            })
    }
}
