//! 从高空飞过时的地图：脚下的地面没有加载，按世界生成规则在后台线程补画。
//!
//! 只填从没画过的列；走近后读到真实方块，补画的会被盖掉。没有玩家建的东西。

use crate::block_colors::BlockColors;
use mw_map::{Column, MapCache};
use mw_play::{FarTerrain, VoxelGame};
use mw_world::Coord;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

type Place = (Coord, Coord);

/// 树冠按这么大的方格估。
const CROWN: i64 = 4;
/// 与小地图量水深的上限一致。
const DEEPEST: i64 = 41;

/// 后台的补画线程。世界给不出远处地表时什么也不做。
#[derive(Default)]
pub(super) struct Aerial {
    link: Option<Link>,
    /// 已经试过装线程。
    tried: bool,
}

struct Link {
    ask: Sender<Vec<Place>>,
    ready: Receiver<Vec<(Place, Column)>>,
}

impl Aerial {
    /// 要 `gaps` 这些列，把之前要的、已经算好的填进 `cache`，返回新填的列。
    pub fn fill(
        &mut self,
        game: &VoxelGame,
        cache: &mut MapCache,
        mut gaps: Vec<Place>,
        colors: &Arc<BlockColors>,
    ) -> Vec<Place> {
        gaps.retain(|&(x, z)| cache.get(x, z).is_none());
        if !gaps.is_empty() && !self.tried {
            // 联机时种子随进服回复才到，给不出就下次再问。
            if let Some(terrain) = game.far_terrain() {
                self.tried = true;
                self.link = start(terrain, colors.clone());
            }
        }
        let Some(link) = &self.link else {
            return Vec::new();
        };
        if !gaps.is_empty() {
            // 线程没了就不再有结果，地图照旧留空。
            let _ = link.ask.send(gaps);
        }
        let mut filled = Vec::new();
        for (at, column) in link.ready.try_iter().flatten() {
            // 等结果的时候那里可能已经加载出来了。
            if cache.get(at.0, at.1).is_none() && cache.insert(at.0, at.1, column) {
                filled.push(at);
            }
        }
        filled
    }
}

/// 收列的位置，算好发回去。发送端丢掉后自己退出。
fn start(terrain: FarTerrain, colors: Arc<BlockColors>) -> Option<Link> {
    let (ask, asked) = channel::<Vec<Place>>();
    let (done, ready) = channel();
    let spawned = std::thread::Builder::new()
        .name("map-aerial".into())
        .spawn(move || {
            for places in asked {
                let columns = places
                    .into_iter()
                    .map(|at| (at, guess(&terrain, &colors, at)))
                    .collect();
                if done.send(columns).is_err() {
                    break;
                }
            }
        });
    spawned.ok().map(|_| Link { ask, ready })
}

/// 这一列从上往下看是什么。
fn guess(terrain: &FarTerrain, colors: &BlockColors, (x, z): Place) -> Column {
    let (x, z) = (x, z);
    let crown = |v: i64| v.div_euclid(CROWN) * CROWN;
    if let Some((y, leaves)) = terrain.canopy(crown(x), crown(z), CROWN) {
        return Column {
            height: y as i32,
            color: colors.of(leaves),
            water: 0,
        };
    }
    let (y, name) = terrain.column(x, z);
    if !name.ends_with("water") {
        return Column {
            height: y as i32,
            color: colors.of(name),
            water: 0,
        };
    }
    let bed = terrain.bed(x, z).min(y - 1);
    Column {
        height: bed as i32,
        color: colors.of("base:sand"),
        water: (y - bed).min(DEEPEST) as u8,
    }
}

#[cfg(all(test, feature = "factory"))]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn places_never_drawn_get_filled_and_known_ones_stay() {
        let dir = tempfile::tempdir().unwrap();
        let (_, mut b, _) = super::super::tests_rig::rig(dir.path());
        for _ in 0..2000 {
            if b.game.far_terrain().is_some() {
                break;
            }
            b.frame(mw_player::FrameInput::default());
            std::thread::sleep(Duration::from_millis(5));
        }
        let (mut aerial, mut cache) = (Aerial::default(), MapCache::default());
        let known = Column {
            height: 7,
            color: [1, 2, 3],
            water: 0,
        };
        cache.insert(0, 0, known);
        let gaps: Vec<_> = (0..40).map(|x| (x * 50, 0)).collect();
        let mut filled = aerial.fill(&b.game, &mut cache, gaps, &Arc::default());
        for _ in 0..2000 {
            if filled.len() == 39 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            filled.extend(aerial.fill(&b.game, &mut cache, Vec::new(), &Arc::default()));
        }
        assert_eq!(filled.len(), 39);
        assert_eq!(cache.get(0, 0), Some(known));
        assert!((1..40).all(|x| cache.get(x * 50, 0).is_some()));
    }
}
