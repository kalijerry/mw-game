//! 事先抄下来的地面。
use crate::ground::{board, PROP};
use crate::Ground;
use mw_drops::{Boarding, Field};
use mw_space::Placed;
use std::collections::BTreeMap;

/// 掉落物自己的大小，加上一段推进里重力多带出来的路，格。
const MARGIN: f32 = 1.0;

/// 主世界的一格。
#[derive(Clone, Copy)]
struct Spot {
    /// 没载入时为 `None`。
    hard: Option<bool>,
    wet: bool,
    flow: [f32; 2],
}

/// 每个掉落物周围几格的副本，加上各座环此刻的姿态。没抄到的地方当作实心。
#[derive(Default)]
pub struct Gathered {
    world: BTreeMap<[i32; 3], Spot>,
    decks: BTreeMap<(u32, [i32; 3]), bool>,
    placed: Vec<(u32, Placed)>,
}

impl Gathered {
    /// 抄下 `drops` 在接下来 `seconds` 秒里够得着的格子。每一项是所在空间、位置和速度。
    #[must_use]
    pub fn around(
        ground: &Ground<'_>,
        drops: impl IntoIterator<Item = (Option<u32>, [f32; 3], [f32; 3])>,
        seconds: f32,
    ) -> Self {
        let mut out = Self {
            placed: ground.decks.iter().map(|d| (d.key, d.placed)).collect(),
            ..Self::default()
        };
        for (space, pos, vel) in drops {
            let Some(space) = space else {
                out.copy_world(ground, reach(pos, vel, seconds, PROP));
                if let Some(b) = ground.board(pos, vel) {
                    out.copy_deck(ground, b.space, reach(b.pos, b.vel, seconds, 0));
                }
                continue;
            };
            out.copy_deck(ground, space, reach(pos, vel, seconds, 0));
        }
        out
    }

    fn copy_world(&mut self, ground: &Ground<'_>, cells: impl Iterator<Item = [i32; 3]>) {
        for cell in cells {
            self.world.entry(cell).or_insert_with(|| {
                let wet = ground.wet(cell);
                Spot {
                    hard: ground.hard(cell),
                    wet,
                    flow: if wet { ground.flow(cell) } else { [0.0; 2] },
                }
            });
        }
    }

    fn copy_deck(&mut self, ground: &Ground<'_>, key: u32, cells: impl Iterator<Item = [i32; 3]>) {
        for cell in cells {
            if let Some(hard) = ground.deck_solid(key, cell) {
                self.decks.insert((key, cell), hard);
            }
        }
    }
}

/// 从 `pos` 以 `vel` 走 `seconds` 秒经过的格子，往下多看 `below` 格。
fn reach(pos: [f32; 3], vel: [f32; 3], seconds: f32, below: i32) -> impl Iterator<Item = [i32; 3]> {
    let end: [f32; 3] = std::array::from_fn(|i| pos[i] + vel[i] * seconds);
    let mut lo: [i32; 3] = std::array::from_fn(|i| (pos[i].min(end[i]) - MARGIN).floor() as i32);
    let hi: [i32; 3] = std::array::from_fn(|i| (pos[i].max(end[i]) + MARGIN).floor() as i32);
    lo[1] -= below;
    (lo[0]..=hi[0]).flat_map(move |x| {
        (lo[1]..=hi[1]).flat_map(move |y| (lo[2]..=hi[2]).map(move |z| [x, y, z]))
    })
}

impl Field for Gathered {
    fn solid(&self, cell: [i32; 3]) -> bool {
        self.world.get(&cell).and_then(|s| s.hard).unwrap_or(true)
    }

    fn wet(&self, cell: [i32; 3]) -> bool {
        self.world.get(&cell).is_some_and(|s| s.wet)
    }

    fn flow(&self, cell: [i32; 3]) -> [f32; 2] {
        self.world.get(&cell).map_or([0.0; 2], |s| s.flow)
    }

    fn deck_solid(&self, space: u32, cell: [i32; 3]) -> Option<bool> {
        self.placed.iter().find(|(key, _)| *key == space)?;
        Some(self.decks.get(&(space, cell)).copied().unwrap_or(true))
    }

    fn board(&self, pos: [f32; 3], vel: [f32; 3]) -> Option<Boarding> {
        let prop = |c| self.world.get(&c).and_then(|s| s.hard) == Some(true);
        let decks = self.placed.iter().map(|(key, placed)| (*key, placed));
        board(self, &prop, decks, (pos, vel))
    }
}
