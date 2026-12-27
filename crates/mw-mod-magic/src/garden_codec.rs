//! 固定长度的苗床快照，保留未结算的扩散毫秒和待出货件数。
use crate::garden::Garden;
use mw_magic::magic_essence_research_later::{CROP_MS, SAPLING_MS};

impl Garden {
    pub(crate) fn save(&self) -> Vec<u8> {
        let mut bytes = vec![1, self.selected, self.infected, self.walls];
        bytes.extend(self.seeds);
        bytes.extend(self.out);
        bytes.extend(self.pulse.to_le_bytes());
        for t in self.left {
            bytes.extend(t.to_le_bytes());
        }
        bytes
    }
    pub(crate) fn load(b: &[u8]) -> Result<Self, String> {
        if b.len() != 55
            || b[0] != 1
            || b[1] >= 4
            || b[2] >= 16
            || b[3] >= 16
            || b[8..15].iter().any(|&n| n > 64)
        {
            return Err("苗床存档无效".into());
        }
        let read = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        let s = Self {
            selected: b[1],
            infected: b[2],
            walls: b[3],
            seeds: b[4..8].try_into().unwrap(),
            out: b[8..15].try_into().unwrap(),
            pulse: read(15),
            left: std::array::from_fn(|i| read(23 + i * 8)),
        };
        if s.pulse >= 60_000 {
            return Err("扩散时间无效".into());
        }
        for (id, ms) in s.seeds.into_iter().zip(s.left) {
            let max = match id {
                0 => 0,
                1 => SAPLING_MS,
                2..=5 => CROP_MS,
                _ => return Err("种苗无效".into()),
            };
            if ms > max {
                return Err("生长时间无效".into());
            }
        }
        Ok(s)
    }
}
