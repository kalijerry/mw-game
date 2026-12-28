//! 联机时机器在不在转：挑出该问服务端的主格，记下答来的状态。
//!
//! 只记当前维度的；换维度时随 [`super::RigStands`] 一起丢掉。

use super::beat::Pace;
use crate::game::VoxelGame;
use mw_factory_host::{Motion, Sight};
use mw_world::{BlockPos, Coord};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// 隔多久问一次。
const EVERY: Duration = Duration::from_millis(500);

/// 服务端答来的状态。
#[derive(Default)]
pub(super) struct Told {
    motions: HashMap<BlockPos, Motion>,
    /// 手上有批的机器走到哪了、什么时候听说的。
    paces: HashMap<BlockPos, (Pace, Instant)>,
    /// 手上在做的料的颜色。
    holds: HashMap<BlockPos, u32>,
    asked: Option<Instant>,
    /// 一次问不完时，下次从第几台接着问。
    from: usize,
}

impl Told {
    pub fn motion(&self, pos: BlockPos) -> Motion {
        self.motions.get(&pos).copied().unwrap_or_default()
    }

    /// 此刻估计做完了多少（0 到 1）和这批要几秒。
    pub fn progress(&self, pos: BlockPos) -> Option<(f32, f32)> {
        let (pace, at) = self.paces.get(&pos)?;
        Some(pace.now(at.elapsed().as_secs_f32()))
    }

    fn hear(&mut self, pos: BlockPos, sight: Sight, at: Instant) {
        self.motions.insert(pos, sight.motion);
        match sight.holds {
            0 => self.holds.remove(&pos),
            color => self.holds.insert(pos, color),
        };
        let before = self.paces.get(&pos);
        let since = before.map(|(p, t)| (*p, at.duration_since(*t).as_secs_f32()));
        match Pace::heard(since, sight.beat) {
            Some(pace) => self.paces.insert(pos, (pace, at)),
            None => self.paces.remove(&pos),
        };
    }

    /// 从 `all` 里轮流取最多 `most` 台。
    fn turn(&mut self, all: &[BlockPos], most: usize) -> Vec<[Coord; 3]> {
        if self.from >= all.len() {
            self.from = 0;
        }
        let count = most.min(all.len());
        let picked = all.iter().cycle().skip(self.from).take(count);
        let picked = picked.map(|p| [p.x, p.y, p.z]).collect();
        self.from += count;
        picked
    }
}

impl VoxelGame {
    /// 该问服务端的机器主格，最多 `most` 台，机器更多时轮流问；没到时间、单机或附近没有机器时为空。
    /// 排成的压板线只问主机架。
    pub fn motion_ask(&mut self, most: usize) -> Option<Vec<[Coord; 3]>> {
        if self.dim.simulation.state().factory.is_some() || !self.remote_ready() {
            return None;
        }
        let rigs = &mut self.dim.rigs;
        if rigs.told.asked.is_some_and(|t| t.elapsed() < EVERY) {
            return None;
        }
        rigs.told.asked = Some(Instant::now());
        let lines = rigs.lines.as_ref();
        let on_line = |p: &BlockPos| lines.is_some_and(|l| l.press_of(*p).is_some());
        let mut all: Vec<BlockPos> = lines.into_iter().flat_map(|l| l.presses()).collect();
        let spots = rigs.chunks.values().flat_map(|c| c.keys());
        all.extend(spots.filter(|p| !on_line(p)));
        // 拆掉的不再记着。
        if rigs.told.motions.len() > 2 * all.len() + most {
            rigs.told.motions.clear();
            rigs.told.paces.clear();
            rigs.told.holds.clear();
        }
        (!all.is_empty()).then(|| rigs.told.turn(&all, most))
    }

    /// 收下服务端的回答。
    pub fn tell_motions(&mut self, told: &[([Coord; 3], Sight)]) {
        let at = Instant::now();
        for (p, sight) in told {
            let pos = BlockPos::new(p[0], p[1], p[2]);
            self.dim.rigs.told.hear(pos, *sight, at);
        }
    }
}

impl super::RigStands {
    /// 有料位的机器此刻该露的料：位置和颜色。`local` 是出图工具直接读本机工厂的口子。
    pub(crate) fn materials<'a>(
        &'a self,
        local: impl Fn(BlockPos) -> Option<u32> + 'a,
    ) -> impl Iterator<Item = ([f64; 3], u32)> + 'a {
        let spots = self.chunks.values().flat_map(|c| c.iter());
        spots.filter_map(move |(pos, spot)| {
            let slot = spot.kind.slot?;
            let told = self.told.holds.get(pos).copied().unwrap_or(0);
            let color = local(*pos).unwrap_or(told);
            let corner = pos.offset(spot.kind.corner);
            let corner = [corner.x, corner.y, corner.z];
            let at = std::array::from_fn(|i| corner[i] as f64 + f64::from(slot[i]));
            (color != 0).then_some((at, color))
        })
    }

    /// 停工机器的主格、机身顶面中点和原因。
    pub(crate) fn stalled(&self) -> impl Iterator<Item = (BlockPos, [f64; 3], Motion)> + '_ {
        let spots = self.chunks.values().flat_map(|c| c.iter());
        spots.filter_map(|(pos, spot)| {
            let why = self.told.motion(*pos);
            if matches!(why, Motion::Idle | Motion::Run) {
                return None;
            }
            let corner = pos.offset(spot.kind.corner);
            let [w, d] = spot.kind.span.map(f64::from);
            let top = [
                corner.x as f64 + w / 2.,
                corner.y as f64 + f64::from(spot.kind.high),
                corner.z as f64 + d / 2.,
            ];
            Some((*pos, top, why))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crowd_larger_than_one_question_takes_turns() {
        let all: Vec<BlockPos> = (0..5).map(|x| BlockPos::new(x, 0, 0)).collect();
        let mut told = Told::default();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..3 {
            let asked = told.turn(&all, 2);
            assert_eq!(asked.len(), 2);
            seen.extend(asked);
        }
        assert_eq!(seen.len(), 5);
        assert_eq!(told.turn(&all[..1], 9), [[0, 0, 0]]);
        assert!(told.turn(&[], 9).is_empty());
    }
}
