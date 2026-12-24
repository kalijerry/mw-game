//! 从 `life` 拆出：`tick_life`、`surroundings`、`on_death`。

use super::*;

impl VoxelGame {
    /// 每帧推进生命。返回本帧新发生的死亡。
    pub(crate) fn tick_life(
        &mut self,
        report: &StepReport,
        survival: Option<&mut Survival<'_>>,
        ms: u32,
        mut activity: mw_mod_diet::Activity,
    ) -> Option<Death> {
        self.tick_lift(report);
        let creative = survival.as_ref().is_some_and(|s| s.mode == Mode::Creative);
        let now = self.dim.simulation.now_ms();
        self.life.dom.sync_mode(
            creative,
            survival.as_deref().is_none_or(|s| s.mode == Mode::Creative),
            now,
        );
        let pending = std::mem::take(&mut self.life.pending_activity);
        activity.merge(&pending);
        let mut died = self.life.pending.take();
        if let Some(l) = report.landed.filter(|l| !self.bounce_on_pad(l)) {
            if !self.player.body.can_fly {
                let amount = fall_damage(self.life.dom.vitals.config(), l.fall);
                let amount = crate::trinket_effects::fall_reduced(survival.as_deref(), amount);
                let amount = self.nutrition().buffs.fall_after(amount);
                let fall_blocks = l.fall.max(0.0).floor() as u32;
                let amount = mw_items::enchant::apply_feather_drop_damage(
                    amount,
                    self.life.armor_ench.fall_reduction_permille,
                    self.life.armor_ench.wind_glide,
                    fall_blocks,
                );
                self.life.last_fall_blocks = fall_blocks;
                let hit = self.life_damage(DamageSource::Fall, amount);
                died = died.or(hit.filter(|h| h.died).map(|h| h.source));
            }
        }
        if !self.life.dom.rec().is_dead() {
            let env = self.surroundings();
            for hit in self.life_tick(env, ms, activity) {
                died = died.or(hit.died.then_some(hit.source));
            }
        }
        let crouching = self.player.body.crouching;
        self.step_enchant_world(survival.as_deref(), crouching);
        if let Some(source) = died {
            return Some(self.on_death(source, survival));
        }
        // 上一次放箱因脚下区块未加载而推迟：加载好后补办，每个死亡序号仍只办一次。
        let rec = self.life.dom.rec();
        if rec.is_dead() && !rec.relic_done {
            if let Some(s) = survival {
                let at = self.player.body.pos;
                self.life_die(s, at);
            }
        }
        None
    }

    pub(super) fn surroundings(&self) -> Surroundings {
        let b = &self.player.body;
        let world = self.dim.streamer.world();
        let kind = |p: DVec3| {
            let at = BlockPos::new(
                p.x.floor() as Coord,
                p.y.floor() as Coord,
                p.z.floor() as Coord,
            );
            let id = world.block(at);
            let class = id.and_then(|id| self.registry.fluid_class(id));
            let def = id.and_then(|id| self.registry.def(id));
            (
                class == Some(mw_world::FluidClass::Lava),
                class == Some(mw_world::FluidClass::Water),
                def.is_some_and(|d| d.solid && d.opaque),
            )
        };
        let (lava, water, _) = kind(b.pos + DVec3::Y * 0.4);
        let (_, head_water, head_solid) = kind(b.pos + DVec3::Y * f64::from(b.eye_height));
        Surroundings {
            in_lava: lava && self.life.armor_ench.magma_reduction_permille < 1_000,
            in_water: water,
            head_in_water: head_water,
            head_in_solid: head_solid,
            below_void: b.pos.y < f64::from(VOID_Y),
            // 自然回复是否允许、是否快回与是否饥饿扣血由饮食域决定，`run_life` 会覆盖这里的值。
            regen: true,
            fast_regen: false,
            regen_percent: self.nutrition().buffs.regen_percent(),
            starving: false,
            max_air_ms: self.life.max_air_ms,
            fire_resist: self.life.fire_resist,
        }
    }

    pub(super) fn on_death(
        &mut self,
        source: DamageSource,
        survival: Option<&mut Survival<'_>>,
    ) -> Death {
        let at = self.player.body.pos;
        let relic = survival.and_then(|s| self.life_die(s, at));
        Death { at, source, relic }
    }
}
