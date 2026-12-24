//! 从 `livestock` 拆出：`interact`、`feed_adult`、`advance`。

use super::*;

impl Livestock {
    /// 对一只牲畜执行手持物品交互。
    pub(crate) fn interact(
        &mut self,
        id: u64,
        species: &str,
        held: &str,
        now: u64,
        host: &mut dyn PastureHost,
    ) -> AnimalUse {
        if species_index(species).is_none() {
            return AnimalUse::Ignored;
        }
        if let Some(rem) = self.status(id, now).juvenile_remaining_ms {
            if held == FODDER_ITEM {
                let remaining_ms = rem.saturating_sub((rem / 4).max(1));
                let matured = remaining_ms == 0;
                self.records.entry(id).or_default().juvenile_until_ms =
                    (!matured).then(|| now.saturating_add(remaining_ms));
                return AnimalUse::FedJuvenile {
                    remaining_ms,
                    matured,
                };
            }
            return match (held, species) {
                (BUCKET_ITEM, ANIMAL_DAIRY_KIND) | (SHEARS_ITEM, ANIMAL_FLEECE_KIND) => {
                    AnimalUse::Juvenile { remaining_ms: rem }
                }
                _ => AnimalUse::Ignored,
            };
        }
        let milk = AnimalUse::Milked {
            item: MILK_ITEM,
            count: 1,
        };
        let shear = AnimalUse::Sheared {
            item: FLEECE_ITEM,
            count: SHEAR_YIELD,
        };
        match (held, species) {
            (BUCKET_ITEM, ANIMAL_DAIRY_KIND) => {
                let r = self.records.entry(id).or_default();
                harvest(&mut r.milk_cooldown_ms, MILK_COOLDOWN_MS, now, milk)
            }
            (SHEARS_ITEM, ANIMAL_FLEECE_KIND) => {
                let r = self.records.entry(id).or_default();
                harvest(&mut r.shear_cooldown_ms, SHEAR_COOLDOWN_MS, now, shear)
            }
            (FODDER_ITEM, _) => self.feed_adult(id, species, now, host),
            _ => AnimalUse::Ignored,
        }
    }

    pub(super) fn feed_adult(
        &mut self,
        id: u64,
        species: &str,
        now: u64,
        host: &mut dyn PastureHost,
    ) -> AnimalUse {
        if let Some(r) = self.records.get(&id) {
            if r.breed_cooldown_ms > now {
                return AnimalUse::Cooldown {
                    remaining_ms: r.breed_cooldown_ms - now,
                };
            }
            if r.love_until_ms.is_some_and(|t| t > now) {
                return AnimalUse::AlreadyInLove;
            }
        }
        let strays = host.strays();
        let none = BTreeSet::new();
        if let Some((mate_id, mid)) = strays
            .iter()
            .find(|s| s.id == id && s.species == species)
            .and_then(|me| self.mate_for(me, &strays, &none, now))
        {
            if let Some(baby_id) = host.spawn(species, mid) {
                self.mark_bred_pair(id, mate_id, baby_id, now);
                return AnimalUse::Bred { baby_id };
            }
        }
        self.records.entry(id).or_default().love_until_ms =
            Some(now.saturating_add(LOVE_DURATION_MS));
        AnimalUse::FedLove
    }

    /// 推进全部个体状态：过期计时器、配对繁殖以及散养成年家禽产蛋。
    pub(crate) fn advance(&mut self, now: u64, penned: &BTreeSet<u64>, host: &mut dyn PastureHost) {
        self.records.retain(|_, r| {
            r.juvenile_until_ms = r.juvenile_until_ms.filter(|&t| t > now);
            r.love_until_ms = r.love_until_ms.filter(|&t| t > now);
            r.breed_cooldown_ms *= u64::from(r.breed_cooldown_ms > now);
            r.milk_cooldown_ms *= u64::from(r.milk_cooldown_ms > now);
            r.shear_cooldown_ms *= u64::from(r.shear_cooldown_ms > now);
            r.juvenile_until_ms.is_some()
                || r.love_until_ms.is_some()
                || r.next_egg_ms.is_some()
                || r.breed_cooldown_ms | r.milk_cooldown_ms | r.shear_cooldown_ms != 0
        });
        let mut strays = host.strays();
        strays.sort_by_key(|s| s.id);
        let mut paired = BTreeSet::new();
        for i in 0..strays.len() {
            let a = &strays[i];
            if paired.contains(&a.id)
                || species_index(&a.species).is_none()
                || !self.can_pair(a, &a.species, now)
            {
                continue;
            }
            if let Some((b_id, mid)) = self.mate_for(a, &strays[i + 1..], &paired, now) {
                if let Some(baby_id) = host.spawn(&a.species, mid) {
                    self.mark_bred_pair(a.id, b_id, baby_id, now);
                    paired.extend([a.id, b_id]);
                }
            }
        }
        for s in &strays {
            if s.species == ANIMAL_FOWL_KIND
                && !penned.contains(&s.id)
                && !self.is_juvenile(s.id, now)
            {
                let r = self.records.entry(s.id).or_default();
                if r.next_egg_ms.is_some_and(|due| now >= due) {
                    host.drop_item(s.pos_mm.map(|v| v.div_euclid(1_000)), EGG_ITEM, 1);
                }
                if r.next_egg_ms.is_none_or(|due| now >= due) {
                    r.next_egg_ms = Some(now.saturating_add(EGG_LAY_INTERVAL_MS));
                }
            }
        }
    }
}
