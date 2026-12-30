//! 洞穴图：头顶 3×3 都有实心顶时，小地图改画人这一层的地面。只在内存里，不写盘；
//! 地表那份缓存照常更新，全屏地图看的还是地表。

use super::map_source::Blocks;
use super::Overlay;
use mw_map::{Column, MapCache, MapSource, Relief, Sweep};
use mw_map_world::{mark_event, BlockSource};
use mw_play::VoxelGame;
use mw_world::{coord, BlockPos, BlockRegistry, Coord, AIR};

/// 洞穴图画多远。
const RADIUS: i32 = 48;
/// 每帧最多读多少列。
const BUDGET: usize = 1200;
/// 往头顶找多高算有顶。
const ROOF: i32 = 48;
/// 从脚下往上几格开始找空处，往下最多找多深。
const ABOVE: i32 = 3;
const BELOW: i32 = 24;

/// 树叶和原木不算屋顶，林子里和砍树时不切过去。
fn is_tree(name: &str) -> bool {
    name.ends_with("leaves") || name.ends_with("log")
}

/// 头顶上方 3×3 的每一列都压着实心方块。
fn roofed(game: &VoxelGame) -> bool {
    let at = mw_player::cell_at(game.player().body.pos);
    let feet = at.y as i32;
    let covered = |dx: Coord, dz: Coord| {
        (feet + 2..feet + ROOF).any(|y| {
            let pos = BlockPos::new(at.x + dx, coord(y), at.z + dz);
            game.block(pos)
                .filter(|b| *b != AIR)
                .and_then(|b| game.registry().def(b))
                .is_some_and(|d| d.solid && !is_tree(&d.name))
        })
    };
    (-1..=1).all(|dx| (-1..=1).all(|dz| covered(dx, dz)))
}

/// 人这一层的一列：先在脚边找到空处，再往下找到地面。整段都是石头的列留空。
struct Floors<'a>(Blocks<'a>);

impl MapSource for Floors<'_> {
    fn column(&self, x: Coord, z: Coord, near_y: i32) -> Option<Column> {
        let src = &self.0;
        let mut open = false;
        for y in (near_y - BELOW..=near_y + ABOVE).rev() {
            let id = src.block(BlockPos::new(x, coord(y), z))?;
            let def = (id != AIR).then(|| src.registry().def(id)).flatten();
            match def {
                Some(d) if d.solid || d.liquid => {
                    if open {
                        return Some(Column {
                            height: y,
                            color: src.color(&d.name),
                            water: u8::from(d.liquid) * 4,
                        });
                    }
                }
                _ => open = true,
            }
        }
        None
    }
}

/// 洞穴图的状态。
pub(super) struct CaveMap {
    cache: MapCache,
    sweep: Sweep,
    on: bool,
    frame: u64,
    read_y: i32,
}

impl Default for CaveMap {
    fn default() -> Self {
        Self {
            cache: MapCache::default(),
            sweep: Sweep::new(RADIUS),
            on: false,
            frame: 0,
            read_y: 0,
        }
    }
}

impl CaveMap {
    /// 眼下该画洞穴图时给出它的缓存。
    pub fn shown(&self) -> Option<&MapCache> {
        self.on.then_some(&self.cache)
    }

    /// 走一帧，返回内容有变的列。`plain` 为真时用地图色。
    fn step(&mut self, game: &VoxelGame, wanted: bool, plain: bool) -> Vec<(Coord, Coord)> {
        let was = self.on;
        self.on = wanted && roofed(game);
        if !self.on {
            return Vec::new();
        }
        let at = mw_player::cell_at(game.player().body.pos);
        let y = at.y as i32;
        let (frame, events) = game.frame_events();
        let fresh = !was || frame.saturating_sub(self.frame) > 1;
        self.sweep.aim((at.x, at.z), y);
        if fresh {
            self.cache = MapCache::default();
            self.cache.set_relief(Relief {
                slope: true,
                depth: false,
            });
        }
        if fresh || (y - self.read_y).abs() >= 2 {
            self.read_y = y;
            self.sweep.mark_all();
        }
        let src = Floors(Blocks::with(game, plain));
        if frame != self.frame {
            events.iter().for_each(|e| mark_event(&mut self.sweep, e));
        }
        self.frame = frame;
        if let Some(water) = src.0 .1.get("base:water") {
            self.cache.set_water_color(water);
        }
        self.cache.refresh(&mut self.sweep, &src, BUDGET)
    }
}

impl Overlay {
    /// 每帧一次：让地表和洞穴两份缓存跟上，再把变了的列交给画面。
    pub(super) fn update_maps(&mut self, game: &VoxelGame) {
        let o = self.mini.opts;
        let relief = Relief {
            slope: o.slope,
            depth: o.depth,
        };
        if self.cache.set_relief(relief) {
            self.gfx.get_mut().mark_dirty();
        }
        if !(self.minimap || self.map.open) {
            return;
        }
        // 等地表缓存读入后再探索，避免读盘结果盖掉这几帧的新列。
        let changed = if self.map_store.loading() {
            Vec::new()
        } else {
            self.map_feed.step(game, &mut self.cache, o.map_colors)
        };
        let was = self.cave.on;
        let wanted = self.minimap && o.cave && !self.limits.no_caves;
        let below = self.cave.step(game, wanted, o.map_colors);
        let gfx = self.gfx.get_mut();
        if was != self.cave.on {
            gfx.mark_dirty();
        }
        match self.cave.shown() {
            Some(cave) => {
                gfx.columns_changed(cave, &below);
                gfx.full_dirty |= !changed.is_empty();
            }
            None => gfx.columns_changed(&self.cache, &changed),
        }
        self.dots.collect(game, &self.cache);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rig;
    use super::*;

    #[test]
    fn a_solid_roof_switches_to_the_floor_under_it_and_leaves_do_not() {
        let (_, mut game, _) = rig();
        let at = mw_player::cell_at(game.player().body.pos);
        let block = |game: &VoxelGame, name: &str| game.registry().lookup(name).unwrap();
        let roof = |game: &mut VoxelGame, id| {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let pos = BlockPos::new(at.x + dx, at.y + 5, at.z + dz);
                    game.set_block(pos, id).unwrap();
                }
            }
        };
        let leaves = block(&game, "base:leaves");
        roof(&mut game, leaves);
        assert!(!roofed(&game));
        let stone = block(&game, "base:stone");
        roof(&mut game, stone);
        assert!(roofed(&game));
        let floor = Floors(Blocks::new(&game))
            .column(at.x, at.z, at.y as i32)
            .unwrap();
        assert!(floor.height < at.y as i32, "画的是脚下的地面，不是屋顶");
        game.set_block(BlockPos::new(at.x, at.y + 5, at.z), AIR)
            .unwrap();
        assert!(!roofed(&game), "3×3 缺一格就不算");
    }
}
