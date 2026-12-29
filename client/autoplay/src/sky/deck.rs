//! 扩岛：从东边蹲着往外接一片圆石台面，机器摆台面上，原来的草地留给树。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_world::{BlockPos, Coord};

/// 岛面方块那一层。
const FLOOR: i64 = 64;
/// 找岛边时看多远。
const SPAN: Coord = 8;
/// 往东接多宽。
const WIDTH: Coord = 12;
/// 接不上时重头再试几轮。
const ROUNDS: u32 = 4;
/// 一次备多少圆石。
const LOT: u32 = 64;

impl Bot {
    /// 台面接好了没有。
    pub fn decked(&self) -> bool {
        self.decked
    }

    /// 站在留给树的草地上时先走到台面上，摆东西才有地方。
    pub(crate) fn step_onto_deck(&mut self) {
        if !self.kept_for_trees(self.cell()) {
            return;
        }
        let Ok(east) = self.island_edge() else {
            return;
        };
        let goal = mid(BlockPos::new(east + WIDTH / 2, FLOOR + 1, 0));
        let _ = self.go(goal, &move |bot, p| {
            p.x > east && !bot.kept_for_trees(p) && bot.is_solid(p.offset([0, -1, 0]))
        });
    }

    /// 把台面铺好；已经铺满时什么都不做。
    pub fn widen_island(&mut self) -> Result<(), Stuck> {
        let east = self.island_edge()?;
        let mut left: Vec<BlockPos> = (1..=WIDTH)
            .flat_map(|x| (-SPAN / 2..=SPAN / 2).map(move |z| (east + x, z)))
            .map(|(x, z)| BlockPos::new(x, FLOOR, z))
            .filter(|p| !self.is_solid(*p))
            .collect();
        // 接不上的站位记下来，先接别处。
        let mut bad: Vec<(BlockPos, BlockPos)> = Vec::new();
        let mut rounds = 0;
        while !left.is_empty() {
            if self.free("cobble") == 0 {
                self.get("cobble", LOT)?;
            }
            // 挑挨着实地、离自己最近的一格，站在那块实地上往外接。
            let me = self.feet();
            let next = left
                .iter()
                .enumerate()
                .filter_map(|(i, &at)| Some((i, at, self.footing(at, &bad)?)))
                .min_by(|a, b| mid(a.2).distance(me).total_cmp(&mid(b.2).distance(me)));
            let Some((i, at, stand)) = next else {
                // 接不上多半是站位一时不好：忘掉失败记录再试几轮，还不行就用已经接好的。
                if rounds == ROUNDS {
                    break;
                }
                rounds += 1;
                bad.clear();
                continue;
            };
            let goal = mid(stand).with_y(stand.y as f32);
            let done = self
                .go(goal, &move |_, p| p == stand)
                .and_then(|()| self.bridge(stand, at));
            match done {
                Ok(()) => {
                    left.swap_remove(i);
                }
                Err(e) => {
                    bad.push((at, stand));
                    self.diary
                        .note(format!("扩岛从 {stand:?} 接 {at:?} 没成：{e}"));
                }
            }
        }
        self.decked = true;
        Ok(())
    }

    /// 岛中线上最东边那块实地的 x。台面接好后再找会找到台面外沿，所以只认草和泥土。
    fn island_edge(&self) -> Result<Coord, Stuck> {
        (-SPAN..=SPAN)
            .rev()
            .find(|&x| {
                let p = BlockPos::new(x, FLOOR, 0);
                matches!(self.name(p), "base:grass" | "base:dirt")
            })
            .ok_or_else(|| "找不到岛边".to_owned())
    }

    /// 能往 `at` 接一块的站位：挨着它的实地上面那格，且站得下。
    fn footing(&self, at: BlockPos, bad: &[(BlockPos, BlockPos)]) -> Option<BlockPos> {
        [[-1, 0, 0], [0, 0, -1], [0, 0, 1], [1, 0, 0]]
            .into_iter()
            .map(|d| at.offset(d))
            .filter(|&base| self.is_solid(base))
            .map(|base| base.offset([0, 1, 0]))
            .find(|&s| {
                !bad.contains(&(at, s)) && !self.is_solid(s) && !self.is_solid(s.offset([0, 1, 0]))
            })
    }

    /// 台面接好后，草和泥土上不再摆东西。
    pub(crate) fn kept_for_trees(&self, at: BlockPos) -> bool {
        self.decked && matches!(self.name(at.offset([0, -1, 0])), "base:grass" | "base:dirt")
    }
}
