//! 受伤、回复、体征与饮食推进、重生：只动体征与饮食两个域。

use crate::game::VoxelGame;
use mw_actions::life::LifeAction;
use mw_items::ItemRegistry;
use mw_mod_diet::Op as DietOp;
use mw_mod_vitals::Op as VitalsOp;
use mw_vitals::{DamageSource, Hit};
use std::sync::Arc;

impl VoxelGame {
    pub(crate) fn life_items(&self) -> Arc<ItemRegistry> {
        self.dim.simulation.state().base.items.clone()
    }

    /// 受伤：经 `run_life` 的 `Damage`。返回实际生效的一击，被免伤、无敌时间或点数为 0 吞掉时为 `None`。
    pub(crate) fn life_damage(&mut self, source: DamageSource, amount: u32) -> Option<Hit> {
        let now = self.dim.simulation.now_ms();
        // 护盾挡直接命中；命令与掉出世界不挡。
        #[cfg(feature = "factory")]
        let amount = match &mut self.life.shield {
            Some(shield) if !matches!(source, DamageSource::Command | DamageSource::Void) => {
                shield.absorb(now, amount)
            }
            _ => amount,
        };
        if amount == 0 {
            return None;
        }
        let raw_amount = if source == DamageSource::Lava {
            mw_items::enchant::apply_magma_damage(
                amount,
                self.life.armor_ench.magma_reduction_permille,
            )
        } else {
            amount
        };
        if raw_amount == 0 {
            return None;
        }
        let amount = if source.bypasses_armor() {
            raw_amount
        } else {
            self.life.armor.reduce_damage(raw_amount)
        };
        let op = VitalsOp::Damage {
            amount,
            cause: source,
        };
        let hit = self.life.dom.preview(op).hits.first().copied();
        let action = LifeAction::Damage {
            amount,
            cause: source,
        };
        let items = self.life_items();
        self.life.dom.light(&items, action, now).ok()?;
        if hit.is_some() && !source.bypasses_armor() && self.life.armor.defense > 0 {
            self.life.pending_armor_wear.push(raw_amount);
            self.on_armor_enchant_hit(source, raw_amount);
        }
        hit
    }

    /// 回复生命，返回实际回复的点数。
    pub(crate) fn life_heal(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let now = self.dim.simulation.now_ms();
        let before = self.life.dom.rec().health();
        let _ = self.life.dom.vitals_op(VitalsOp::Heal { amount: n }, now);
        self.life.dom.rec().health() - before
    }

    /// 重生：体征满格，饱腹条补满，进食进度清零。
    pub(crate) fn life_revive(&mut self) {
        let now = self.dim.simulation.now_ms();
        let _ = self.life.dom.vitals_op(VitalsOp::Respawn, now);
        let _ = self.life.dom.diet_op(DietOp::Refill, now);
        self.life.hunger.reset_eating();
    }
}
