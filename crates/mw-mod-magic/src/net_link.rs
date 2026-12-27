//! 不靠相邻的两种连接：谐镜两两配对、同频谐罐就近成组。
//! 都按位置自动决定，不需要输入频码或连线命令，结果只取决于当前摆放与放置先后。

use crate::net::EssenceNet;
use crate::net_pipe::Pipe;
use crate::net_tank::{Tank, TankKind};
use crate::tuning::{LINKED_GROUP, PAIR_RANGE};
use mw_runtime::BlockPos;
use std::collections::BTreeMap;

/// 每轴都在配对距离内。
fn near(a: BlockPos, b: BlockPos) -> bool {
    let range = u64::from(PAIR_RANGE.unsigned_abs());
    a.x.abs_diff(b.x) <= range && a.y.abs_diff(b.y) <= range && a.z.abs_diff(b.z) <= range
}

/// 离 `at` 最近的另一面镜，同样近取坐标序在前的。
fn nearest(pipes: &BTreeMap<BlockPos, Pipe>, at: BlockPos) -> Option<BlockPos> {
    pipes
        .iter()
        .filter(|(p, s)| s.mirror && **p != at && near(at, **p))
        .map(|(p, _)| *p)
        .min_by_key(|p| {
            let d = u128::from(at.x.abs_diff(p.x))
                + u128::from(at.y.abs_diff(p.y))
                + u128::from(at.z.abs_diff(p.z));
            (d, *p)
        })
}

/// `at` 这面镜的对面：互为最近的两面镜才算一对。
pub(crate) fn partner(pipes: &BTreeMap<BlockPos, Pipe>, at: BlockPos) -> Option<BlockPos> {
    if !pipes.get(&at)?.mirror {
        return None;
    }
    let other = nearest(pipes, at)?;
    (nearest(pipes, other) == Some(at)).then_some(other)
}

/// 库存实际记在哪个罐上。
pub(crate) fn root(tanks: &BTreeMap<BlockPos, Tank>, at: BlockPos) -> BlockPos {
    tanks.get(&at).and_then(|t| t.share).unwrap_or(at)
}

impl EssenceNet {
    /// 放一个谐罐。同频谐罐并入距离内还没满员的最近一组，否则自成一组。
    pub(crate) fn place_tank(&mut self, pos: BlockPos, kind: TankKind) {
        let mut tank = Tank::new(kind);
        if kind == TankKind::Linked {
            let size = |root: BlockPos| {
                1 + self
                    .tanks
                    .values()
                    .filter(|t| t.share == Some(root))
                    .count()
            };
            tank.share = self
                .tanks
                .iter()
                .filter(|(p, t)| t.kind == kind && t.share.is_none() && near(pos, **p))
                .map(|(p, _)| *p)
                .find(|p| size(*p) < LINKED_GROUP);
        }
        self.tanks.insert(pos, tank);
    }

    /// 拆掉一个谐罐，返回随它带走的库存。主罐拆掉时库存交给组里下一个，不带走。
    pub(crate) fn remove_tank(&mut self, pos: BlockPos) -> Option<Tank> {
        let mut gone = self.tanks.remove(&pos)?;
        let mut rest = self.tanks.iter().filter(|(_, t)| t.share == Some(pos));
        if let Some(heir) = rest.next().map(|(p, _)| *p) {
            for t in self.tanks.values_mut().filter(|t| t.share == Some(pos)) {
                t.share = Some(heir);
            }
            if let Some(t) = self.tanks.get_mut(&heir) {
                t.share = None;
                t.held = std::mem::take(&mut gone.held);
            }
        }
        Some(gone)
    }
}
