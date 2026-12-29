//! 从 `death` 拆出：`plan_relic`。

use super::*;

impl AuthorityState {
    /// 在已死亡的体征副本上办遗物，把结果并进 `plan`。
    pub(super) fn plan_relic(
        &self,
        player: PlayerId,
        (seq, cause): (u64, DamageSource),
        scratch: VitalsState,
        plan: &mut HurtPlan,
    ) -> Result<()> {
        let core = self
            .players
            .state
            .core(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        // 开了死亡不掉落时和创造一样：不放箱、不散落，只标记已办。
        let loses = matches!(core.mode, Mode::Survival | Mode::Adventure)
            && !self.server.srv_world.keeps_inventory();
        // 权威位姿：在线位置验证过的脚底位置，没有则用玩家表里的位姿；掉出世界改在出生点。
        let feet = self.player_feet(player).unwrap_or(core.pose.pos);
        let base = if feet[1] < 1.0 {
            self.world_spawn()
        } else {
            feet
        };
        let home = base.map(|c| c.floor() as Coord);
        let reach = death_site::MAX_RING + 2;
        let (lo, hi) = (
            home.map(|c| c - coord(reach)),
            home.map(|c| c + coord(reach) + 2),
        );
        let terrain = LocalTerrain::gather(
            self.terrain_snapshot()?,
            &self.catalog.block_table,
            &self.chunk_revs,
            lo,
            hi,
        );
        let wants = loses && !death_scatter::belongings(self, player).is_empty();
        let site = wants
            .then(|| death_site::find(self, player, home, &terrain))
            .flatten();
        let frame = site.and_then(|s| death_site::frame(home, s, &terrain));
        let site = site.filter(|_| frame.is_some());
        let shown = frame.unwrap_or(home);
        let cells = death_site::near(shown);
        let boxes = self.chests.snap(&cells);
        let terrain = OnlyCell::new(terrain, shown, site);
        // 位姿一律用上面选定的权威位置；落点在邻域外时给规划看移过的位置，只用于选格。
        let seen = match frame {
            Some(f) if f != home => f.map(|c| c as f64 + 0.5),
            _ => base,
        };
        let snap = self.players.snap(player, Some(seen));
        let drops = DropsSnap::new(None, self.world.revision(DROPS_ID).unwrap_or(0));
        let diet = Diets::new();
        let env = env_stub()?;
        let views = LifeViews {
            base: BaseViews {
                player: &snap,
                terrain: &terrain,
                containers: &boxes,
                drops: &drops,
                gate: &mw_runtime::action::OpenGate,
            },
            vitals: &scratch,
            diet: &diet,
            env: &env,
        };
        let now = self.world.now_ms();
        let req = request(player, now, LifeAction::Die { seq });
        let out = run_life(&views, &req).map_err(|r| anyhow!("death rejected: {r:?}"))?;
        let LifeStages {
            base: relic,
            vitals,
            ..
        } = out.stages;
        let [13, state, rest @ ..] = out.output.as_slice() else {
            bail!("unexpected death receipt");
        };
        let mut notice = DeathNotice {
            seq,
            relic: None,
            moved: 0,
            cause,
        };
        // 第一步总带体征写入与通知；遗物箱、散落的第一种物品并进同一步。
        let mut first = Step {
            vitals: Some((vitals, Some(notice))),
            // 推进里死亡时，同一步里的饮食推进不能丢。
            diet: plan.steps.first().and_then(|s| s.diet.clone()),
            ..Step::default()
        };
        let mut rest_steps = Vec::new();
        if *state == 2 {
            let mut rest = rest;
            let at = mw_coord::take3(&mut rest)?;
            ensure!(Some(at) == site, "relic landed off the chosen site");
            notice.relic = Some(at);
            notice.moved = u32::from_le_bytes(rest.try_into()?);
            first.player = relic.player;
            first.terrain = relic.terrain.iter().collect();
            first.containers = relic.containers;
            first.handoff = Handoff::Relic;
        } else if loses {
            // 没放成箱：散在原地；散不下的种类留在身上，只标记已办。
            let mut steps =
                death_scatter::plan(self, player, [base[0], base[1] + 0.5, base[2]])?.into_iter();
            if let Some(s) = steps.next() {
                first.player = s.player;
                first.drops = s.drops;
                first.handoff = s.handoff;
            }
            rest_steps = steps.collect();
        }
        first.vitals = first.vitals.map(|(v, _)| (v, Some(notice)));
        plan.steps = std::iter::once(first).chain(rest_steps).collect();
        plan.notice = Some(notice);
        Ok(())
    }
}
