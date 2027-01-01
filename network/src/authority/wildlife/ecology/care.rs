//! 纯底座生物繁殖配对、幼体成长/停长金花、命名牌与拴绳状态维护。

use super::super::base_ecology::{mix64, passive_animal_spec, BreedPairState};
use super::rules::{
    dist_sq_mm, egg_lay_interval_ms, spawn_wool_color, BREED_RADIUS_MM, LOVE_WINDOW_MS,
    MAX_NAME_TAG_CHARS,
};
use super::{BreedResult, EcologyHost, LeashTarget};
use mw_coord::Coord;

impl EcologyHost {
    /// 将新出生的幼体记录为未成熟状态。
    pub(in crate::authority) fn mark_baby(&mut self, id: u64, born_at_ms: u64) -> bool {
        let Some(rec) = self.records.get_mut(&id) else {
            return false;
        };
        rec.born_at_ms = Some(born_at_ms);
        rec.growth_frozen = false;
        self.rev = self.rev.wrapping_add(1);
        true
    }

    /// 生物是否受保护（拥有命名牌或拴绳时免除超距退场）。
    pub(in crate::authority) fn is_protected(&self, id: u64) -> bool {
        self.records
            .get(&id)
            .is_some_and(|r| r.name_tag.is_some() || r.leash.is_some())
    }

    /// 判定生物当前是否仍为幼体（`growth_frozen` 时永久维持幼体）。
    pub(in crate::authority) fn is_baby(&self, id: u64, now_ms: u64) -> bool {
        let Some(rec) = self.records.get(&id) else {
            return false;
        };
        let Some(born_at) = rec.born_at_ms else {
            return false;
        };
        if rec.growth_frozen {
            return true;
        }
        let Some(spec) = passive_animal_spec(&rec.kind) else {
            return false;
        };
        now_ms.saturating_sub(born_at) < spec.growth_ms
    }

    /// 推进未冻结幼体成熟判定，返回本次长大的个体编号列表。
    pub(in crate::authority) fn advance_growth(&mut self, now_ms: u64) -> Vec<u64> {
        let mut matured = Vec::new();
        for (&id, rec) in &mut self.records {
            let (Some(born), false) = (rec.born_at_ms, rec.growth_frozen) else {
                continue;
            };
            let Some(spec) = passive_animal_spec(&rec.kind) else {
                continue;
            };
            if now_ms.saturating_sub(born) >= spec.growth_ms {
                rec.born_at_ms = None;
                matured.push(id);
            }
        }
        if !matured.is_empty() {
            self.rev = self.rev.wrapping_add(1);
        }
        matured
    }

    /// 使用停长金花永久冻结幼体成长；仅对未冻结的幼体返回 `true`。
    pub(in crate::authority) fn freeze_growth(&mut self, id: u64, now_ms: u64) -> bool {
        if !self.is_baby(id, now_ms) {
            return false;
        }
        let Some(rec) = self.records.get_mut(&id) else {
            return false;
        };
        if rec.growth_frozen {
            return false;
        }
        rec.growth_frozen = true;
        self.rev = self.rev.wrapping_add(1);
        true
    }

    /// 写入命名牌文本（去首尾空白，非空且不超过 [`MAX_NAME_TAG_CHARS`]）。
    pub(in crate::authority) fn set_name_tag(&mut self, id: u64, raw: &str) -> bool {
        let clean = raw.trim();
        if clean.is_empty() || clean.chars().count() > MAX_NAME_TAG_CHARS {
            return false;
        }
        let Some(rec) = self.records.get_mut(&id) else {
            return false;
        };
        rec.name_tag = Some(clean.to_owned());
        self.rev = self.rev.wrapping_add(1);
        true
    }

    /// 绑定或解除拴绳关系。
    pub(in crate::authority) fn set_leash(&mut self, id: u64, target: Option<LeashTarget>) -> bool {
        let Some(rec) = self.records.get_mut(&id) else {
            return false;
        };
        if rec.leash == target {
            return false;
        }
        rec.leash = target;
        self.rev = self.rev.wrapping_add(1);
        true
    }

    /// 按种类初始化自然生成动物的毛色与下蛋计时（确保确定性且可持久化）。
    pub(in crate::authority) fn init_spawned(
        &mut self,
        id: u64,
        kind: &str,
        seed: u64,
        now_ms: u64,
    ) {
        if kind == "base:meadow_sheep" {
            let color = spawn_wool_color(seed, id);
            if let Some(rec) = self.records.get_mut(&id) {
                rec.wool_color = color;
                self.rev = self.rev.wrapping_add(1);
            }
        } else if kind == "base:farm_fowl" {
            let seq = self.egg_seq;
            self.egg_seq = seq.wrapping_add(1);
            let wait = egg_lay_interval_ms(seed, id, seq);
            if let Some(rec) = self.records.get_mut(&id) {
                rec.next_egg_ms = Some(now_ms.saturating_add(wait));
                self.rev = self.rev.wrapping_add(1);
            }
        }
    }

    /// 设定绵羊毛色（限定 0..=15），用于繁殖继承或染色。
    pub(in crate::authority) fn set_wool_color(&mut self, id: u64, color: u8) -> bool {
        let Some(rec) = self.records.get_mut(&id) else {
            return false;
        };
        let next = color % 16;
        if rec.wool_color == next {
            return false;
        }
        rec.wool_color = next;
        self.rev = self.rev.wrapping_add(1);
        true
    }

    /// 从双亲确定性推导幼体毛色（优先按种子奇偶在父母毛色间选择）。
    pub(in crate::authority) fn inherit_wool_color(
        &self,
        seed: u64,
        child_id: u64,
        parent_a: u64,
        parent_b: u64,
    ) -> u8 {
        let ca = self.records.get(&parent_a).map_or(0, |r| r.wool_color);
        let cb = self.records.get(&parent_b).map_or(ca, |r| r.wool_color);
        if mix64(seed ^ child_id) & 1 == 0 {
            ca
        } else {
            cb
        }
    }

    /// 解开绑在指定栅栏坐标上的全部生物，返回被解开的生物编号列表。
    pub(in crate::authority) fn untie_fence(
        &mut self,
        fence: [Coord; 3],
        new_target: Option<LeashTarget>,
    ) -> Vec<u64> {
        let mut changed = Vec::new();
        for (&id, rec) in &mut self.records {
            if rec.leash == Some(LeashTarget::Fence(fence)) {
                rec.leash = new_target;
                changed.push(id);
            }
        }
        if !changed.is_empty() {
            self.rev = self.rev.wrapping_add(1);
        }
        changed
    }

    /// 把指定玩家手持牵引的全部生物拴系到栅栏坐标，返回转移数量。
    pub(in crate::authority) fn tie_leashed_to_fence(
        &mut self,
        holder: u64,
        fence: [Coord; 3],
    ) -> usize {
        let mut moved = 0;
        for rec in self.records.values_mut() {
            if rec.leash == Some(LeashTarget::Holder(holder)) {
                rec.leash = Some(LeashTarget::Fence(fence));
                moved += 1;
            }
        }
        if moved > 0 {
            self.rev = self.rev.wrapping_add(1);
        }
        moved
    }

    /// 使用 [`BreedPairState`] 执行喂食与附近同种伴侣配对。
    pub(in crate::authority) fn try_feed_and_breed(
        &mut self,
        id: u64,
        pos_mm: [Coord; 3],
        mates: &[(u64, String, [Coord; 3])],
        now_ms: u64,
    ) -> BreedResult {
        if self.is_baby(id, now_ms) {
            return BreedResult::NotReady;
        }
        let Some(rec) = self.records.get(&id) else {
            return BreedResult::Ignored;
        };
        let Some(spec) = passive_animal_spec(&rec.kind) else {
            return BreedResult::Ignored;
        };
        let kind = rec.kind.clone();
        if rec
            .last_bred_at_ms
            .is_some_and(|t| now_ms.saturating_sub(t) < spec.breed_cooldown_ms)
        {
            return BreedResult::NotReady;
        }
        let max_sq = i128::from(BREED_RADIUS_MM) * i128::from(BREED_RADIUS_MM);
        let partner = mates.iter().find_map(|(mid, mkind, mpos)| {
            if *mid == id || *mkind != kind || self.is_baby(*mid, now_ms) {
                return None;
            }
            let mrec = self.records.get(mid)?;
            let fed = mrec.fed_at_ms?;
            if now_ms.saturating_sub(fed) > LOVE_WINDOW_MS {
                return None;
            }
            if mrec
                .last_bred_at_ms
                .is_some_and(|t| now_ms.saturating_sub(t) < spec.breed_cooldown_ms)
            {
                return None;
            }
            (dist_sq_mm(pos_mm, *mpos) <= max_sq).then_some((*mid, fed))
        });
        if let Some((partner_id, partner_fed)) = partner {
            let mut pair = BreedPairState::from_spec(spec);
            pair.feed_parent_a(partner_fed);
            pair.feed_parent_b(now_ms);
            if pair.try_breed(now_ms) {
                if let Some(a) = self.records.get_mut(&partner_id) {
                    a.fed_at_ms = None;
                    a.last_bred_at_ms = Some(now_ms);
                }
                if let Some(b) = self.records.get_mut(&id) {
                    b.fed_at_ms = None;
                    b.last_bred_at_ms = Some(now_ms);
                }
                self.rev = self.rev.wrapping_add(1);
                return BreedResult::Bred {
                    partner: partner_id,
                };
            }
        }
        if let Some(rec) = self.records.get_mut(&id) {
            rec.fed_at_ms = Some(now_ms);
            self.rev = self.rev.wrapping_add(1);
        }
        BreedResult::Fed
    }
}
