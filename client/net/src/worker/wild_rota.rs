//! 每轮生物同步问哪些区块：身边的每轮都问，远处的每轮轮一批。线路快的时候，远处有生物的再多问一些。
//!
//! 视距 12 装满时有几千块，每轮全问一遍在高延迟下要十几秒，别的同步都得等着。身边的生物也要等
//! 整轮回来才更新，所以慢线路上一块也不多问。
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Unbounded};
use std::time::Duration;

/// 远处区块一轮至少问多少个，不分有没有生物。
const FAR: usize = 64;
/// 线路快时，远处有生物的区块一轮最多再多问多少个。
const EXTRA: usize = 192;
/// 每次加多少。
const STEP: usize = 64;
/// 一轮这么快就回来，下一轮多问一些。
const FAST: Duration = Duration::from_millis(150);
/// 一轮超过同步间隔就会拖慢身边的生物，马上不再多问。
const SLOW: Duration = super::SYNC_INTERVAL;
/// 退回去以后隔多少轮才再试。
const REST: u32 = 40;

/// 远处区块轮到了哪里。记的是位置而不是序号，中途增减区块也不会跳过谁。
#[derive(Debug, Default)]
pub(super) struct Rota {
    far: Option<ChunkPos>,
    busy: Option<ChunkPos>,
    extra: usize,
    rest: u32,
}

impl Rota {
    /// 一轮问完花了 `took`；没问成算最慢。
    pub(super) fn landed(&mut self, took: Duration) {
        self.rest = self.rest.saturating_sub(1);
        if took > SLOW {
            if self.extra > 0 {
                self.rest = REST;
            }
            self.extra = 0;
        } else if took <= FAST && self.rest == 0 {
            self.extra = (self.extra + STEP).min(EXTRA);
        }
    }

    /// 从看得见的区块 `all` 里挑出这一轮要问的，不重复。`center` 是玩家所在区块，不知道就全问。
    pub(super) fn pick(
        &mut self,
        all: BTreeSet<ChunkPos>,
        center: Option<ChunkPos>,
        occupied: impl Fn(ChunkPos) -> bool,
    ) -> Vec<ChunkPos> {
        let Some(c) = center else {
            return all.into_iter().collect();
        };
        let near = |p: &ChunkPos| {
            p.x.abs_diff(c.x) <= 2 && p.y.abs_diff(c.y) <= 1 && p.z.abs_diff(c.z) <= 2
        };
        let (near, mut far): (BTreeSet<_>, BTreeSet<_>) = all.into_iter().partition(near);
        let mut now: Vec<_> = near.into_iter().collect();
        turn(&mut self.far, &far, FAR, &mut now);
        if self.extra > 0 {
            for p in &now {
                far.remove(p);
            }
            far.retain(|p| occupied(*p));
            turn(&mut self.busy, &far, self.extra, &mut now);
        }
        now
    }
}

/// 从上次停下的地方接着取至多 `most` 个，到头绕回来。
fn turn(
    last: &mut Option<ChunkPos>,
    all: &BTreeSet<ChunkPos>,
    most: usize,
    out: &mut Vec<ChunkPos>,
) {
    let from = last.map_or(Unbounded, Excluded);
    let rest = all.range((from, Unbounded)).chain(all);
    let before = out.len();
    out.extend(rest.take(most.min(all.len())));
    if out.len() > before {
        *last = out.last().copied();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::Coord;
    use std::collections::BTreeMap;

    const HALF: Coord = 18;

    fn field() -> BTreeSet<ChunkPos> {
        (-HALF..HALF)
            .flat_map(|x| (-HALF..HALF).map(move |z| ChunkPos::new(x, 0, z)))
            .collect()
    }

    /// 跑 `rounds` 轮，给出每个区块两次被问之间最多隔几轮。
    fn gaps(
        rounds: usize,
        took: Duration,
        occupied: impl Fn(ChunkPos) -> bool,
    ) -> BTreeMap<ChunkPos, usize> {
        let mut rota = Rota::default();
        for _ in 0..3 {
            rota.landed(took);
        }
        let mut last: BTreeMap<_, usize> = field().into_iter().map(|p| (p, 0)).collect();
        let mut worst: BTreeMap<_, usize> = field().into_iter().map(|p| (p, 0)).collect();
        for round in 1..=rounds {
            let asked = rota.pick(field(), Some(ChunkPos::new(0, 0, 0)), &occupied);
            assert!(asked.len() <= 25 + FAR + if took <= FAST { EXTRA } else { 0 });
            rota.landed(took);
            let set: BTreeSet<_> = asked.iter().copied().collect();
            assert_eq!(set.len(), asked.len(), "同一轮不能重复问");
            for p in set {
                let gap = round - last.insert(p, round).unwrap();
                worst.entry(p).and_modify(|w| *w = gap.max(*w));
            }
        }
        for (p, at) in last {
            worst.entry(p).and_modify(|w| *w = (rounds - at).max(*w));
        }
        worst
    }

    #[test]
    fn far_animals_are_asked_for_every_round_when_there_are_few() {
        let herd = |p: ChunkPos| p.x >= 10 && p.z >= 10;
        let gaps = gaps(60, FAST, herd);
        let most = |want: bool| {
            let of = gaps.iter().filter(|(p, _)| herd(**p) == want);
            of.map(|(_, g)| *g).max().unwrap()
        };
        assert_eq!(most(true), 1);
        // 空着的照旧慢慢轮，20 轮以内总会问到。
        assert!(most(false) <= 20, "{}", most(false));
    }

    #[test]
    fn a_field_full_of_animals_is_covered_within_seven_rounds() {
        let worst = gaps(60, FAST, |_| true).into_values().max().unwrap();
        assert!(worst <= 7, "{worst}");
    }

    #[test]
    fn a_slow_line_is_never_asked_for_more_than_before() {
        let worst = gaps(60, SLOW * 2, |_| true).into_values().max().unwrap();
        assert!(worst <= 20, "{worst}");
    }

    #[test]
    fn asking_for_more_stops_at_once_when_the_line_cannot_keep_up() {
        let mut rota = Rota::default();
        let asked = |rota: &mut Rota| {
            rota.pick(field(), Some(ChunkPos::new(0, 0, 0)), |_| true)
                .len()
        };
        let least = asked(&mut rota);
        rota.landed(FAST);
        assert_eq!(asked(&mut rota), least + STEP);
        rota.landed(SLOW * 2);
        for _ in 1..REST {
            assert_eq!(asked(&mut rota), least);
            rota.landed(FAST);
        }
        rota.landed(FAST);
        assert_eq!(asked(&mut rota), least + STEP);
    }

    #[test]
    fn chunks_coming_and_going_do_not_make_the_turn_skip_anyone() {
        let mut rota = Rota::default();
        let mut left = field();
        let mut all = field();
        for round in 0..20 {
            for p in rota.pick(all.clone(), Some(ChunkPos::new(0, 0, 0)), |_| true) {
                left.remove(&p);
            }
            // 每轮拿走一个已经问过的，排在后面的不能因此被跳过。
            let gone = ChunkPos::new(-HALF, 0, round - HALF);
            all.remove(&gone);
        }
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn without_a_player_everything_is_asked() {
        let asked = Rota::default().pick(field(), None, |_| true);
        assert_eq!(asked.len(), field().len());
    }
}
