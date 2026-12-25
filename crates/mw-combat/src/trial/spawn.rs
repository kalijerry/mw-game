//! 试炼的确定性刷怪坐标、波次生成与首领词缀分配。

use super::{
    SpawnOrder, Trial, TrialPhase, DEFAULT_WAVES, TRIAL_BOSS_BASE_HP, TRIAL_BOSS_ENRAGE_MS,
    TRIAL_BOSS_KIND,
};
use crate::{judge, pick_affixes, Affix};
use mw_coord::Coord;

impl Trial {
    pub(super) fn alloc_id(&mut self) -> u64 {
        let id = self.next_entity_id;
        self.next_entity_id = self.next_entity_id.saturating_add(1);
        self.entities.insert(id);
        id
    }

    pub(super) fn ring_pos(&self, seed: u64, run_id: u64, wave: u32, slot: u32) -> [Coord; 3] {
        let r: Coord =
            8 + i64::from(judge(seed, &[run_id, u64::from(wave), u64::from(slot), 0]) % 9);
        let dir = judge(seed, &[run_id, u64::from(wave), u64::from(slot), 1]) % 8;
        let (dx, dz) = match dir {
            0 => (r, 0),
            1 => (r, r),
            2 => (0, r),
            3 => (-r, r),
            4 => (-r, 0),
            5 => (-r, -r),
            6 => (0, -r),
            _ => (r, -r),
        };
        [
            self.anchor[0].saturating_add(dx),
            self.anchor[1],
            self.anchor[2].saturating_add(dz),
        ]
    }

    pub(super) fn spawn_wave(&mut self, seed: u64, run_id: u64, wave_num: u32) -> Vec<SpawnOrder> {
        let spec = DEFAULT_WAVES[(wave_num - 1) as usize];
        let mut orders = Vec::with_capacity(spec.budget as usize);
        for slot in 0..spec.budget {
            let pick = judge(seed, &[run_id, u64::from(wave_num), u64::from(slot), 2]) as usize;
            let kind = spec.mob_pool[pick % spec.mob_pool.len()].to_owned();
            let pos = self.ring_pos(seed, run_id, wave_num, slot);
            let id = self.alloc_id();
            orders.push(SpawnOrder {
                entity_id: id,
                wave: wave_num,
                kind,
                pos,
                base_hp: spec.base_hp,
                is_boss: false,
                affixes: Vec::new(),
            });
        }
        orders
    }

    pub(super) fn spawn_boss(
        &mut self,
        seed: u64,
        run_id: u64,
        at_ms: u64,
    ) -> (u64, Vec<Affix>, SpawnOrder) {
        let affixes = pick_affixes(
            5_000 + (judge(seed, &[run_id, 10]) % 5_000),
            judge(seed, &[run_id, 11]),
            judge(seed, &[run_id, 12]),
        );
        let id = self.alloc_id();
        let pos = self.ring_pos(seed, run_id, DEFAULT_WAVES.len() as u32 + 1, 0);
        let order = SpawnOrder {
            entity_id: id,
            wave: DEFAULT_WAVES.len() as u32 + 1,
            kind: TRIAL_BOSS_KIND.to_owned(),
            pos,
            base_hp: TRIAL_BOSS_BASE_HP,
            is_boss: true,
            affixes: affixes.clone(),
        };
        self.phase = TrialPhase::Boss {
            run_id,
            boss_id: id,
            phase: 1,
            affixes: affixes.clone(),
            enrage_at_ms: at_ms.saturating_add(TRIAL_BOSS_ENRAGE_MS),
        };
        (id, affixes, order)
    }
}
