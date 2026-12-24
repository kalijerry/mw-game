//! 小地图跟着世界更新：按世界事件和玩家移动标记可能变了的列，只重读这些列。

use super::map_aerial::Aerial;
use crate::block_colors::{self, BlockColors};
use mw_map::{Column, MapCache, MapSource, Sweep};
use mw_map_world::{mark_event, mark_height, BlockSource, WorldColumns};
use mw_play::VoxelGame;
use mw_world::{coord, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord};
use std::cell::RefCell;
use std::sync::Arc;

/// 玩家周围多少列以内保持最新。
const RADIUS: i32 = 80;
/// 每帧最多重读多少列。
const BUDGET: usize = 1600;

/// 本局已载入的方块，不触发世界生成。第二项是方块在地图上的颜色。
pub(super) struct Blocks<'a>(pub &'a VoxelGame, pub Arc<BlockColors>);

impl<'a> Blocks<'a> {
    /// 配上当前材质包的颜色。
    pub fn new(game: &'a VoxelGame) -> Self {
        Self(game, block_colors::current())
    }

    /// `plain` 为真时不看材质包，用固定的地图色。
    pub fn with(game: &'a VoxelGame, plain: bool) -> Self {
        thread_local!(static PLAIN: Arc<BlockColors> = Arc::default());
        match plain {
            true => Self(game, PLAIN.with(Arc::clone)),
            false => Self::new(game),
        }
    }
}

impl BlockSource for Blocks<'_> {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.block(p)
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.0.registry()
    }
    fn color(&self, name: &str) -> [u8; 3] {
        self.1.of(name)
    }
    fn is_air(&self, chunk: ChunkPos) -> bool {
        self.0.chunk_is_air(chunk)
    }
}

/// 读列时顺手记下：人在的那层已经加载、往下却找不到地面的列。那是飞得太高，地面在加载范围之外。
struct Seen<'a> {
    src: &'a Blocks<'a>,
    gaps: RefCell<Vec<(Coord, Coord)>>,
}

impl MapSource for Seen<'_> {
    fn column(&self, x: Coord, z: Coord, near_y: i32) -> Option<Column> {
        let found = WorldColumns(self.src).column(x, z, near_y);
        if found.is_none() && self.src.block(BlockPos::new(x, coord(near_y), z)).is_some() {
            self.gaps.borrow_mut().push((x, z));
        }
        found
    }
}

/// 地图刷新进度：待重读的列，以及读到了哪一帧的事件。
pub(super) struct MapFeed {
    sweep: Sweep,
    seen: Option<u64>,
    aerial: Aerial,
    /// 缓存里的列是按哪张颜色表读的。
    colors: Option<Arc<BlockColors>>,
}

impl Default for MapFeed {
    fn default() -> Self {
        Self {
            sweep: Sweep::new(RADIUS),
            seen: None,
            aerial: Aerial::default(),
            colors: None,
        }
    }
}

impl MapFeed {
    /// 标记这一帧可能变了的列并重读一批，返回内容有变的列。
    /// 中间漏过帧（地图关着、刚换维度）时整个方形重读。
    pub fn step(
        &mut self,
        game: &VoxelGame,
        cache: &mut MapCache,
        plain: bool,
    ) -> Vec<(Coord, Coord)> {
        let at = mw_player::cell_at(game.player().body.pos);
        let src = Blocks::with(game, plain);
        cache.set_water_color(src.1.of("base:water"));
        let recolored = !self.colors.as_ref().is_some_and(|c| Arc::ptr_eq(c, &src.1));
        if recolored {
            // 换了材质包：周围整个重读，高空补画的线程也换新表。
            self.colors = Some(src.1.clone());
            self.aerial = Aerial::default();
        }
        let (frame, events) = game.frame_events();
        let seen = self.seen.replace(frame);
        let old_y = self.sweep.near_y();
        self.sweep.aim((at.x, at.z), at.y as i32);
        let followed = seen == Some(frame) || seen.is_some_and(|s| s + 1 == frame);
        if followed && !recolored {
            mark_height(&mut self.sweep, &src, old_y);
            if seen != Some(frame) {
                events.iter().for_each(|e| mark_event(&mut self.sweep, e));
            }
        } else {
            self.sweep.mark_all();
        }
        let columns = Seen {
            src: &src,
            gaps: RefCell::default(),
        };
        let mut changed = cache.refresh(&mut self.sweep, &columns, BUDGET);
        let gaps = columns.gaps.into_inner();
        changed.extend(self.aerial.fill(game, cache, gaps, &src.1));
        changed
    }

    /// 还排着队的列数。
    #[cfg(test)]
    pub fn pending(&self) -> usize {
        self.sweep.pending()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rig;
    use super::*;
    use mw_world::coord;

    /// 真实游戏里：站着不动后一列都不排，改一格只重读那一列，漏了帧就整体重读。
    #[test]
    fn a_still_player_reads_nothing_until_a_block_changes() {
        let (_, mut game, _) = rig();
        let (mut feed, mut cache) = (MapFeed::default(), MapCache::default());
        let mut quiet = 0;
        for _ in 0..2000 {
            game.frame(&Default::default(), 1. / 60.);
            feed.step(&game, &mut cache, false);
            let (_, events) = game.frame_events();
            let calm = events.is_empty() && feed.pending() == 0 && !cache.is_empty();
            quiet = if calm { quiet + 1 } else { 0 };
            if quiet > 120 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(quiet > 120, "静止的世界应当停止重读");

        let at = mw_player::cell_at(game.player().body.pos);
        let (x, z) = (at.x + 3, at.z);
        let near = |game: &VoxelGame| WorldColumns(&Blocks::new(game)).column(x, z, at.y as i32);
        let old = near(&game).unwrap();
        let stone = game.registry().lookup("base:stone").unwrap();
        let above = BlockPos::new(x, coord(old.height + i32::from(old.water) + 5), z);
        game.set_block(above, stone).unwrap();
        game.frame(&Default::default(), 1. / 60.);
        assert_eq!(feed.step(&game, &mut cache, false), [(x, z)]);
        assert_eq!(cache.get(x, z).unwrap().height, above.y as i32);

        // 地图关着的几帧里有改动，再打开时也要跟上。
        game.set_block(above, mw_world::AIR).unwrap();
        for _ in 0..3 {
            game.frame(&Default::default(), 1. / 60.);
        }
        feed.step(&game, &mut cache, false);
        assert!(feed.pending() > 0);
        while feed.pending() > 0 {
            feed.step(&game, &mut cache, false);
        }
        assert_eq!(cache.get(x, z), near(&game));
    }
}
