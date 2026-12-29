//! 炼药锅上方滴水石滴落检测与定时推进（64 位 `Coord` 安全）。

use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_sandbox::cauldron::DripSource;

impl AuthorityState {
    /// 推进全部活跃炼药锅的上方滴水石承接计时（每个模拟刻调用）。
    pub(in crate::authority) fn step_cauldrons(&mut self) -> Result<()> {
        if self.tools.cauldrons.cauldrons.is_empty() {
            return Ok(());
        }
        let now = self.world.now_ms();
        let cur_dim = self.route.cur_dim.as_str().to_owned();
        let positions: Vec<_> = self.tools.cauldrons.cauldrons.keys().cloned().collect();
        let Ok(snap) = self.terrain_snapshot() else {
            return Ok(());
        };
        let mut sources = std::collections::BTreeMap::new();
        for (dim, pos) in positions {
            if dim != cur_dim {
                continue;
            }
            let (Some(up1), Some(up2)) = (pos[1].checked_add(1), pos[1].checked_add(2)) else {
                continue;
            };
            let local = crate::authority::act_terrain::LocalTerrain::gather(
                snap,
                &self.catalog.block_table,
                &self.chunk_revs,
                [pos[0], up1, pos[2]],
                [pos[0], up2, pos[2]],
            );
            let name_at = |y| {
                mw_mod_terrain::TerrainRead::block(&local, [pos[0], y, pos[2]])
                    .and_then(|b| self.catalog.block_names.get(b.0 as usize))
                    .map(String::as_str)
            };
            if !name_at(up1).is_some_and(|n| n.contains("dripstone")) {
                continue;
            }
            let src = match name_at(up2) {
                Some("base:water") => DripSource::Water,
                Some("base:lava") => DripSource::Lava,
                _ => DripSource::None,
            };
            if src != DripSource::None {
                sources.insert((dim, pos), src);
            }
        }
        self.tools.cauldrons.step_with(now, |dim, pos| {
            sources
                .get(&(dim.to_owned(), pos))
                .copied()
                .unwrap_or(DripSource::None)
        });
        Ok(())
    }
}
