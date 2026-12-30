//! 驾驶时留住船体周围物理要用的地形区块，和玩家的观测窗口独立。
use super::yard::Yard;
use crate::authority::state::AuthorityState;
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Unbounded};

/// 一个维度最多额外留住这么多船体区块。足以容纳合法船体旋转后的包围盒。
const PER_DIMENSION: usize = 8192;
/// 同一模拟刻最多补几个区块。没有补齐之前，车队照常冻结该船。
const LOAD_PER_TICK: usize = 8;
/// 读盘失败或常驻区块满时，稍后再试。
const RETRY_MS: u64 = 500;

#[derive(Default)]
pub(super) struct CraftTerrain {
    held: BTreeSet<ChunkPos>,
    over_budget: BTreeSet<PlayerId>,
    retry_at: u64,
    last_tried: Option<ChunkPos>,
}

/// 只计算这艘船额外需要的区块，超预算就及早停止。
fn additional(
    held: &BTreeSet<ChunkPos>,
    chunks: impl Iterator<Item = ChunkPos>,
    limit: usize,
) -> Option<Vec<ChunkPos>> {
    let room = limit.saturating_sub(held.len());
    let add: Vec<_> = chunks
        .filter(|pos| !held.contains(pos))
        .take(room + 1)
        .collect();
    (add.len() <= room).then_some(add)
}

/// 达到本刻限额后，下次从最后试过的区块之后继续。读不出的区块不会挡住别的船。
fn next_missing(
    held: &BTreeSet<ChunkPos>,
    after: Option<ChunkPos>,
    mut is_resident: impl FnMut(ChunkPos) -> bool,
) -> Vec<ChunkPos> {
    let ahead = held.range((after.map_or(Unbounded, Excluded), Unbounded));
    let wrapped = after.into_iter().flat_map(|pos| held.range(..=pos));
    ahead
        .chain(wrapped)
        .copied()
        .filter(|&pos| !is_resident(pos))
        .take(LOAD_PER_TICK)
        .collect()
}

fn needed(yard: &Yard, limit: usize) -> (BTreeSet<ChunkPos>, BTreeSet<PlayerId>) {
    let mut held = BTreeSet::new();
    let mut over_budget = BTreeSet::new();
    for (&key, driver) in &yard.drivers {
        match additional(&held, yard.fleet.physics_chunks(key), limit) {
            Some(chunks) => held.extend(chunks),
            None => {
                over_budget.insert(driver.player);
            }
        }
    }
    (held, over_budget)
}

impl AuthorityState {
    /// 已驻留的船体区块不能在下一次加载时被挤掉，直到驾驶员离开或船移走。
    pub(in crate::authority) fn craft_holds(&self, pos: ChunkPos) -> bool {
        self.decks.craft_terrain.held.contains(&pos)
    }

    /// 给正常视野和现有加载票之外的船体物理额外预留的区块数。
    pub(in crate::authority) fn craft_held_count(&self) -> usize {
        self.decks.craft_terrain.held.len()
    }

    pub(super) fn hold_craft_terrain(&mut self, now: u64) {
        let Some(yard) = self
            .decks
            .yard
            .as_ref()
            .filter(|yard| !yard.drivers.is_empty())
        else {
            self.dim.decks.craft_terrain = CraftTerrain::default();
            return;
        };
        if !self.has_chunk_loader() {
            return;
        }
        let limit = self.craft_chunk_budget().min(PER_DIMENSION);
        let (held, over_budget) = needed(yard, limit);
        let old = std::mem::replace(&mut self.dim.decks.craft_terrain.over_budget, over_budget);
        let notify: Vec<_> = self
            .decks
            .craft_terrain
            .over_budget
            .difference(&old)
            .copied()
            .collect();
        for player in notify {
            self.dim
                .decks
                .tell(player, "船体周围需要的区块超过当前驻留预算".into());
        }
        self.dim.decks.craft_terrain.held = held;
        let terrain = &self.decks.craft_terrain;
        if now < terrain.retry_at && !terrain.held.is_empty() {
            return;
        }
        let missing = next_missing(&terrain.held, terrain.last_tried, |pos| {
            self.is_resident(pos)
        });
        let terrain = &mut self.dim.decks.craft_terrain;
        terrain.last_tried = missing.last().copied();
        if missing.is_empty() {
            terrain.retry_at = 0;
            return;
        }
        // 预加载不发放玩家的读取或编辑授权，区块仍受现有的全服常驻上限约束。
        let count = match self.ensure_resident_many(&missing) {
            Ok(loaded) => loaded,
            Err(err) => {
                eprintln!("mw-network: 船体周围区块加载失败：{err:#}");
                0
            }
        };
        if count < missing.len() {
            self.dim.decks.craft_terrain.retry_at = now.saturating_add(RETRY_MS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_batch_does_not_starve_another_ships_chunks() {
        let n = mw_world::Coord::try_from(LOAD_PER_TICK).unwrap();
        let chunks: BTreeSet<_> = (0..n * 2).map(|x| ChunkPos::new(x, 0, 0)).collect();
        let failed = next_missing(&chunks, None, |_| false);
        assert_eq!(failed.len(), LOAD_PER_TICK);
        assert!(failed.iter().all(|p| p.x < n));
        let healthy = next_missing(&chunks, failed.last().copied(), |_| false);
        assert_eq!(healthy.len(), LOAD_PER_TICK);
        assert!(healthy.iter().all(|p| p.x >= n));
        assert_eq!(
            next_missing(&chunks, healthy.last().copied(), |p| p.x >= n),
            failed
        );
    }

    #[test]
    fn keeps_a_rotated_large_envelope_and_only_charges_unshared_chunks() {
        let span = |start| {
            (start..start + 18).flat_map(|x| {
                (0..4).flat_map(move |y| (0..18).map(move |z| ChunkPos::new(x, y, z)))
            })
        };
        let held: BTreeSet<_> = additional(&BTreeSet::new(), span(0), PER_DIMENSION)
            .unwrap()
            .into_iter()
            .collect();
        assert_eq!(held.len(), 18 * 4 * 18);
        let one_more_row = 4 * 18;
        let limit = held.len() + one_more_row;
        assert_eq!(
            additional(&held, span(1), limit).unwrap().len(),
            one_more_row
        );
        assert!(additional(&held, span(1), limit - 1).is_none());
        assert!(additional(&held, span(0), held.len()).unwrap().is_empty());
    }
}
