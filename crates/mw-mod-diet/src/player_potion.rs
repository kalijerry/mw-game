//! 玩家身上的限时增益（药剂与熏晒腌食品）：开始、到点、并进增益、存取。
//! 药效表在 `mw_diet::POTIONS`，食品表在 `mw_diet::PRESERVED`。

use crate::PlayerDiet;
use mw_diet::{
    potion_family, potion_index, potion_ms, preserved_index, timed_effect, Buffs, Ward,
    PRESERVED_MS, WARDS,
};

impl PlayerDiet {
    /// 是药剂就开始计时并返回真。药剂不算一餐；同一基料的药（不分瓶型）再喝一瓶换成新的、重新计时。
    pub(super) fn drink(&mut self, key: &str) -> bool {
        let Some(i) = potion_index(key) else {
            return false;
        };
        let family = potion_family(key);
        self.potions.retain(|p| {
            timed_effect(usize::from(p.0)).is_none_or(|e| potion_family(e.0) != family)
        });
        self.start(i, potion_ms(key));
        true
    }

    /// 吃下熏晒腌的食品就开始它的增益；别的食物什么也不做。
    pub(super) fn savor(&mut self, key: &str) {
        if let Some(i) = preserved_index(key) {
            self.start(i, PRESERVED_MS);
        }
    }

    fn start(&mut self, index: usize, ms: u32) {
        self.potions.retain(|p| p.0 != index as u8);
        self.potions.push((index as u8, ms));
    }

    fn effects(&self) -> impl Iterator<Item = (&'static str, Buffs)> + '_ {
        self.potions
            .iter()
            .filter_map(|p| timed_effect(usize::from(p.0)))
    }

    pub(super) fn tick_potions(&mut self, ms: u64) {
        let ms = u32::try_from(ms).unwrap_or(u32::MAX);
        for p in &mut self.potions {
            p.1 = p.1.saturating_sub(ms);
        }
        self.potions.retain(|p| p.1 > 0);
    }

    pub(super) fn with_potions(&self, buffs: Buffs) -> Buffs {
        self.effects().fold(buffs, |b, e| b.merged(e.1))
    }

    /// 生效中的药剂此刻是否挡着这类伤害。
    pub fn warded(&self, ward: Ward) -> bool {
        self.effects().any(|e| WARDS.contains(&(e.0, ward)))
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
                [i, a, b, c, d] if timed_effect(usize::from(i)).is_some() => {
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
    use mw_diet::POTION_MS;

    #[test]
    fn preserved_food_fills_and_buffs_longer_than_a_potion() {
        let mut p = PlayerDiet::new(mw_diet::Intensity::Relaxed);
        p.exert_micro(40_000_000);
        let before = p.bar();
        assert!(p.eat_food("base:smoked_meat", 7, 1000, false, &[]));
        assert!(p.bar() > before);
        p.advance(u64::from(POTION_MS) + 1);
        assert_eq!(p.effects().count(), 1);
        let saved = PlayerDiet::read_potions(&p.potion_bytes()).unwrap();
        assert_eq!(saved, p.potions);
        p.advance(u64::from(PRESERVED_MS));
        assert_eq!(p.effects().count(), 0);
    }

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
