//! 整座直接放下会把人围在里面（#4061）：放完或只剩人占着的格子时，把走不出去的人挪到最近能走开的地方。
//! 占着的格子本来就跳过、回到队里，人挪开后照常补上。

use crate::authority::state::AuthorityState;
use mw_session::PlayerId;
use mw_world::Coord;
use std::collections::{BTreeSet, VecDeque};

/// 从落脚处能走到这么多格就算没被围住。
const ROOM: usize = 400;
/// 往外最多找多远。
const REACH: Coord = 32;

type Cell = [Coord; 3];

/// 这一格能不能过人；没载入的当作空的，不因为看不见就挪人。
fn open(st: &AuthorityState, at: Cell) -> bool {
    st.block_at(at)
        .is_none_or(|b| !st.catalog.block_table.is_solid(b))
}

fn fits(st: &AuthorityState, [x, y, z]: Cell) -> bool {
    open(st, [x, y, z]) && open(st, [x, y + 1, z])
}

/// 只靠走、跳一格和往下掉，能不能走出这一小块。
fn walks_out(st: &AuthorityState, from: Cell) -> bool {
    let mut seen = BTreeSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some([x, y, z]) = queue.pop_front() {
        // 悬空只能往下掉，否则一级级“踩空气”总能爬出去。
        let mut next = Vec::with_capacity(9);
        if open(st, [x, y - 1, z]) {
            next.push([x, y - 1, z]);
        } else {
            let jump = open(st, [x, y + 2, z]);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                next.push([x + dx, y, z + dz]);
                if jump {
                    next.push([x + dx, y + 1, z + dz]);
                }
            }
        }
        for to in next {
            if fits(st, to) && seen.insert(to) {
                if seen.len() >= ROOM {
                    return true;
                }
                queue.push_back(to);
            }
        }
    }
    false
}

/// 离 `from` 最近、脚下踩得住又走得开的格子。
fn way_out(st: &AuthorityState, from: Cell) -> Option<Cell> {
    for r in 1..=REACH {
        let mut shell = Vec::new();
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dy.abs()).max(dz.abs()) == r {
                        shell.push([dx, dy, dz]);
                    }
                }
            }
        }
        shell.sort_by_key(|[x, y, z]| x * x + y * y + z * z);
        for [dx, dy, dz] in shell {
            let at = [from[0] + dx, from[1] + dy, from[2] + dz];
            if fits(st, at) && !open(st, [at[0], at[1] - 1, at[2]]) && walks_out(st, at) {
                return Some(at);
            }
        }
    }
    None
}

impl AuthorityState {
    /// 把本维度里被围住的人挪出去，返回挪了谁。站在环上、载具上的不算。
    pub(super) fn unwall(&mut self, people: &[(PlayerId, [f64; 3])]) -> Vec<PlayerId> {
        let mut moved = Vec::new();
        for &(player, feet) in people {
            if self.player_pose(player).is_none_or(|p| p.aboard.is_some()) {
                continue;
            }
            let cell = [feet[0], feet[1] + 0.01, feet[2]].map(|v| v.floor() as Coord);
            if walks_out(self, cell) {
                continue;
            }
            let Some([x, y, z]) = way_out(self, cell) else {
                continue;
            };
            let to = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
            if crate::authority::presence::arrive(self, player, to).is_ok() {
                moved.push(player);
            }
        }
        moved
    }
}
