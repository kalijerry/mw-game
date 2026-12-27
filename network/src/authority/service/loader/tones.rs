//! 每个维度按水平区块列缓存水色与降水。只在插入新列时淘汰最早的一列。

use mw_world::{ChunkPos, Coord, WaterTones};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

const MAX_TONE_COLUMNS: usize = 4096;
type Column = (Coord, Coord);

#[derive(Default)]
struct Entries {
    values: HashMap<Column, Option<WaterTones>>,
    order: VecDeque<Column>,
}

#[derive(Default)]
pub(super) struct ToneColumns(Mutex<Entries>);

impl ToneColumns {
    pub(super) fn get_or_sample(
        &self,
        pos: ChunkPos,
        sample: impl FnOnce() -> Option<WaterTones>,
    ) -> Option<WaterTones> {
        let key = (pos.x, pos.z);
        if let Some(value) = self.0.lock().unwrap().values.get(&key) {
            return *value;
        }
        // 同一列的不同高度可能同时载入。锁外算气候，回填时只让第一份结果入队。
        let made = sample();
        let mut entries = self.0.lock().unwrap();
        if let Some(value) = entries.values.get(&key) {
            return *value;
        }
        if entries.order.len() == MAX_TONE_COLUMNS {
            let oldest = entries.order.pop_front().unwrap();
            entries.values.remove(&oldest);
        }
        entries.order.push_back(key);
        entries.values.insert(key, made);
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    #[test]
    fn return_trip_keeps_the_last_window_even_for_empty_tones() {
        let limit = MAX_TONE_COLUMNS as Coord;
        for n in [limit - 1, limit, limit + 1, 2 * limit] {
            let cache = ToneColumns::default();
            let mut samples = 0;
            for i in (0..n).chain((0..n).rev()) {
                let expected = (i % 3 != 0).then_some([i as u8; 128]);
                let result = cache.get_or_sample(ChunkPos::new(-i, 1, -17), || {
                    samples += 1;
                    expected
                });
                assert_eq!(result, expected);
                assert_eq!(
                    cache.get_or_sample(ChunkPos::new(-i, -3, -17), || panic!("同列重算")),
                    expected
                );
            }
            assert_eq!(samples, n + (n - limit).max(0));
            let entries = cache.0.lock().unwrap();
            assert_eq!(entries.values.len(), entries.order.len());
            assert_eq!(entries.values.len(), n.min(limit) as usize);
        }
    }

    #[test]
    fn neighboring_columns_use_both_horizontal_coordinates() {
        let cache = ToneColumns::default();
        let first = ChunkPos::new(-1, 0, 0);
        let second = ChunkPos::new(-1, 0, -1);
        cache.get_or_sample(first, || None);
        let mark = Some([1; 128]);
        assert_eq!(cache.get_or_sample(second, || mark), mark);
        assert_eq!(cache.get_or_sample(first, || panic!("默认标记丢失")), None);
    }

    #[test]
    fn unique_stream_and_oversized_forward_loop_have_no_hits() {
        let cache = ToneColumns::default();
        let mut samples = 0;
        for pass in 1..=2 {
            for x in 0..=MAX_TONE_COLUMNS as Coord {
                cache.get_or_sample(ChunkPos::new(x, 0, 1), || {
                    samples += 1;
                    None
                });
            }
            assert_eq!(samples, pass * (MAX_TONE_COLUMNS + 1));
        }
    }

    #[test]
    fn different_loaders_do_not_share_their_climate() {
        use mw_worldgen::water_tone::chunk_water_tones;
        let a = ToneColumns::default();
        let b = ToneColumns::default();
        let pos = (-32..=32)
            .map(|x| ChunkPos::new(x, 1, 1))
            .find(|&p| chunk_water_tones(123, p) != chunk_water_tones(42, p))
            .expect("需要两个气候不同的样本");
        for (cache, seed) in [(&a, 123), (&b, 42), (&a, 123)] {
            assert_eq!(
                cache.get_or_sample(pos, || chunk_water_tones(seed, pos)),
                chunk_water_tones(seed, pos)
            );
        }
    }

    #[test]
    fn simultaneous_fills_take_only_one_slot_and_do_not_evict_twice() {
        let cache = ToneColumns::default();
        for x in 0..MAX_TONE_COLUMNS as Coord {
            cache.get_or_sample(ChunkPos::new(x, 0, 0), || None);
        }
        let both_missed = Barrier::new(2);
        std::thread::scope(|group| {
            for y in [1, 2] {
                let (cache, wait) = (&cache, &both_missed);
                group.spawn(move || {
                    cache.get_or_sample(ChunkPos::new(-1, y, 0), || {
                        wait.wait();
                        None
                    });
                });
            }
        });
        let entries = cache.0.lock().unwrap();
        assert_eq!(entries.order.front(), Some(&(1, 0)));
        assert_eq!(entries.order.len(), MAX_TONE_COLUMNS);
        assert_eq!(entries.values.len(), MAX_TONE_COLUMNS);
        assert_eq!(entries.values.get(&(-1, 0)), Some(&None));
    }
}
