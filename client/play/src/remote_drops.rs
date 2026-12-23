//! 远端掉落物元数据、防复活版本水位与随舱局部渲染查询。

use crate::remote_life::{chunk, RemoteLife};
use crate::VoxelGame;
use mw_mod_drops::ItemDrop;
use mw_world::{ChunkPos, Coord};

/// 与地形同版的掉落物。携带外层坐标（归属区块）、局部坐标（随舱显示）、空间标识与采样时刻。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteDrop {
    /// 掉落编号。
    pub id: u64,
    /// 外层世界毫米坐标（决定归属区块）。
    pub pos_mm: [Coord; 3],
    /// 所属参考系内的局部毫米坐标（普通世界等于 `pos_mm`）。
    pub local_pos_mm: [Coord; 3],
    /// 所属维度标识（例如 `"base:overworld"`）。
    pub dim: String,
    /// 所属附着空间编号（`None` 为普通世界）。
    pub space_id: Option<u32>,
    /// 所属参考系标识（例如 `"base:world"` 或 `"space:7"`）。
    pub frame: String,
    /// 权威采样时刻（游戏毫秒）。
    pub time_ms: u64,
    /// 单调递增发布版本号。
    pub version: u64,
    /// 物品键。
    pub item: String,
    /// 数量。
    pub count: u32,
}

/// 单个远端掉落物的本地跟踪记录（供随舱局部渲染与旧帧防复活查询）。
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct RemoteDropEntry {
    pub(crate) chunk: ChunkPos,
    pub(crate) version: u64,
    pub(crate) time_ms: u64,
    pub(crate) dim: String,
    pub(crate) space_id: Option<u32>,
    pub(crate) frame: String,
    pub(crate) local_pos_mm: [Coord; 3],
    pub(crate) drop: ItemDrop,
}

impl VoxelGame {
    /// 载具和大环上的掉落物跟着走：按格子坐标和结构此刻的姿态，重算它们在主世界的位置。
    ///
    /// 服务端隔一阵才发一次，大环一秒能走上百格；照发来时的位置画，东西会来回跳，捡也捡不着。
    pub(crate) fn carry_remote_drops(&mut self) {
        let Some(life) = &self.remote_life else {
            return;
        };
        let aboard = life.drop_meta.iter().filter_map(|(&id, e)| {
            let at = e.local_pos_mm.map(|v| v as f32 / 1000.0);
            Some((id, self.deck_point(e.space_id?, at)?))
        });
        let moved: Vec<_> = aboard.collect();
        let life = self.remote_life.as_mut().expect("上面刚看过");
        for (id, at) in moved {
            if let Some((_, _, drop)) = life.drops.get_mut(&id) {
                drop.pos = at.to_array();
            }
        }
    }
}

pub(crate) fn replace_chunk_drops(
    state: &mut RemoteLife,
    pos: ChunkPos,
    revision: u64,
    items: &mw_items::ItemRegistry,
    drops: impl IntoIterator<Item = RemoteDrop>,
    watch: Option<([Coord; 3], u32)>,
) -> Vec<(u64, u32)> {
    let mut old = Vec::new();
    let mut removed = Vec::new();
    state.drops.retain(|&id, (p, _, pile)| {
        if *p != pos {
            return true;
        }
        if watch.is_some_and(|(at, range)| {
            (0..3).all(|i| at[i].abs_diff(pile.pos[i].floor() as Coord) <= range as _)
        }) {
            old.push((id, pile.count));
        }
        state.drop_meta.remove(&id);
        removed.push(id);
        false
    });
    let mut seen = std::collections::BTreeSet::new();
    for d in drops {
        let ver = d.version.max(revision);
        if chunk(d.pos_mm) != pos
            || state.drop_high_water.get(&d.id).is_some_and(|&hw| hw > ver)
            || state.drops.get(&d.id).is_some_and(|(_, r, _)| *r >= ver)
        {
            continue;
        }
        let key = d.item.strip_prefix("base:").unwrap_or(&d.item);
        let item = items.id(key).map_or(u32::MAX, |id| id.0);
        let drop = ItemDrop {
            id: d.id,
            pos: d.pos_mm.map(|n| n as f64 / 1000.),
            vel: [0.; 3],
            item,
            count: d.count,
            age: 0.,
            delay: 0.,
        };
        seen.insert(d.id);
        state.drop_high_water.insert(d.id, ver);
        state.drops.insert(d.id, (pos, ver, drop));
        state.drop_meta.insert(
            d.id,
            RemoteDropEntry {
                chunk: pos,
                version: ver,
                time_ms: d.time_ms,
                dim: d.dim,
                space_id: d.space_id,
                frame: d.frame,
                local_pos_mm: d.local_pos_mm,
                drop,
            },
        );
    }
    for id in removed {
        if !seen.contains(&id) {
            state
                .drop_high_water
                .entry(id)
                .and_modify(|v| *v = (*v).max(revision))
                .or_insert(revision);
        }
    }
    old
}
