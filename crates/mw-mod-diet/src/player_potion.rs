//! 玩家身上的药剂计时：喝、到点、并进增益、存取。药效表在 `mw_diet::POTIONS`。

use crate::PlayerDiet;
use mw_diet::{potion_index, Buffs, Ward, POTIONS, POTION_MS, WARDS};

impl PlayerDiet {
    /// 是药剂就开始计时并返回真。药剂不算一餐；同一种再喝一瓶重新计时。
    pub(super) fn drink(&mut self, key: &str) -> bool {
        let Some(i) = potion_index(key) else {
            return false;
        };
        self.potions.retain(|p| p.0 != i as u8);
        self.potions.push((i as u8, POTION_MS));
        true
    }

    pub(super) fn tick_potions(&mut self, ms: u64) {
        let ms = u32::try_from(ms).unwrap_or(u32::MAX);
        for p in &mut self.potions {
            p.1 = p.1.saturating_sub(ms);
        }
        self.potions.retain(|p| p.1 > 0);
    }

    pub(super) fn with_potions(&self, buffs: Buffs) -> Buffs {
        self.potions
            .iter()
            .fold(buffs, |b, p| b.merged(POTIONS[usize::from(p.0)].1))
    }

    /// 生效中的药剂此刻是否挡着这类伤害。
    pub fn warded(&self, ward: Ward) -> bool {
        self.potions.iter().any(|p| {
            let key = POTIONS[usize::from(p.0)].0;
            WARDS.contains(&(key, ward))
        })
    }

    /// 最早到点的药剂还有多久。
    pub(super) fn next_potion(&self) -> Option<u64> {
        self.potions.iter().map(|p| u64::from(p.1)).min()
    }

    /// 药剂部分的字节：每瓶序号一字节加剩余毫秒。
    pub(super) fn potion_bytes(&self) -> Vec<u8> {
        self.potions
            .iter()
            .flat_map(|&(i, ms)| [i].into_iter().chain(ms.to_le_bytes()))
            .collect()
    }

    pub(super) fn read_potions(bytes: &[u8]) -> Result<Vec<(u8, u32)>, String> {
        bytes
            .chunks(5)
            .map(|c| match *c {
                [i, a, b, c, d] if usize::from(i) < POTIONS.len() => {
                    Ok((i, u32::from_le_bytes([a, b, c, d])))
                }
                _ => Err("药剂状态非法".into()),
            })
            .collect()
    }
}

#[cfg(test)]
mod potion_tests {
    use super::*;
    use mw_diet::DietRules;

    #[test]
    fn breath_and_heat_potions_ward_until_they_run_out() {
        let mut d = PlayerDiet::fresh();
        assert!(!d.warded(Ward::Breath));
        assert!(d.eat_food("base:potion_breath", 0, 0, true, &[]));
        assert!(d.warded(Ward::Breath) && !d.warded(Ward::Heat));
        assert!(d.eat_food("base:potion_heat", 0, 0, true, &[]));
        d.advance(u64::from(POTION_MS));
        assert!(!d.warded(Ward::Breath) && !d.warded(Ward::Heat));
    }

    #[test]
    fn drinking_times_out_and_survives_a_save() {
        let rules = DietRules {
            nutrients: true,
            variety: true,
        };
        let mut d = PlayerDiet::fresh();
        assert!(d.eat_food("base:potion_light", 0, 0, true, &[]));
        assert_eq!(d.nutrition(&rules).buffs.move_speed, 20);
        assert_eq!(d.nutrition(&rules).variety, 0, "药剂不算一餐");
        assert_eq!(d.next_decay(), Some(u64::from(POTION_MS)));
        let mut back = PlayerDiet::from_text(&d.text()).unwrap();
        assert_eq!(back, d);
        back.advance(u64::from(POTION_MS));
        assert_eq!(back.nutrition(&rules).buffs, Buffs::default());
        assert_eq!(back.next_decay(), None);
    }
}
