//! 从 `crew` 拆出：`step_crews`、`step_crew`、`name_list`。

use super::*;

impl AuthorityState {
    /// 把各队推进一个世界步长。
    pub(in super::super) fn step_crews(&mut self) -> Result<()> {
        self.hold_crew_sites()?;
        if self.wildlife.crews.works.is_empty() {
            return Ok(());
        }
        let ground = self.crew_ground()?;
        let depot_block = self.catalog.block_table.id(DEPOT_BLOCK);
        let players: Vec<PlayerId> = self.wildlife.crews.works.keys().copied().collect();
        for player in players {
            let works = &mut self.wildlife.crews.works;
            let mut work = works.remove(&player).context("crew work")?;
            let quick = self.step_instant(player, &mut work.instant, &ground);
            let done = self.step_crew(player, &mut work, &ground, depot_block);
            if work.crew.home().is_some() || work.build.is_some() || work.instant.is_some() {
                self.wildlife.show_units(&mut work.units, &work.crew);
                self.wildlife.crews.works.insert(player, work);
            } else {
                self.wildlife.recall_units(&mut work.units);
            }
            quick.and(done)?;
        }
        Ok(())
    }

    pub(super) fn step_crew(
        &mut self,
        player: PlayerId,
        work: &mut Work,
        ground: &Ground,
        depot_block: Option<BlockId>,
    ) -> Result<()> {
        if let Some((depot, bytes)) = work.saved.take() {
            work.build = Build::revive(depot, &bytes, ground);
        }
        // 挖填用着别的工程仓时，搭建等它收工。
        if let Some(build) = &work.build {
            if work.crew.home().is_none() {
                work.crew.order(build.depot, Vec::new());
            }
            work.crew.set_standby(work.crew.home() == Some(build.depot));
        }
        let Some(depot) = work.crew.home() else {
            return Ok(());
        };
        // 工程仓所在区块没加载就原地等。
        let Some(now) = self.crew_block(player, depot) else {
            return Ok(());
        };
        if Some(now) != depot_block || !self.may_use_depot(player, depot) {
            work.crew.cancel();
            work.build = work.build.take().filter(|b| b.depot != depot);
            self.online
                .chat
                .tell(player, "工程仓不在了或不再归你使用，工程单位已收工".into())?;
            return Ok(());
        }
        let ms = self.world.tick_ms();
        if let Some(core) = self.players.core(player) {
            work.creative = core.mode == Mode::Creative;
        }
        let material = work.material.as_deref();
        let stock = Stock {
            depot,
            material: material.and_then(|n| self.catalog.block_table.id(n)),
            free: work.creative,
        };
        let build = work.build.as_mut().filter(|b| b.depot == depot);
        let mut yard = Yard::new(self, player, stock, ground, build);
        let done = work.crew.advance(ms, &mut yard);
        yard.finish()?;
        if work.build.as_ref().is_some_and(|b| b.remaining() == 0) {
            work.build = None;
            work.crew.set_standby(false);
            self.online.chat.tell(player, "搭建完成".into())?;
        }
        let stall = work.crew.take_new_stall();
        let short = work.build.as_ref().map_or(Vec::new(), Build::missing);
        if stall == Some(Stall::NoMaterial) && !short.is_empty() {
            let text = format!(
                "缺料暂停：{}。补进工程仓、附近箱子或库网后自动继续",
                self.name_list(&short)
            );
            self.online.chat.tell(player, text)?;
            return Ok(());
        }
        let text = match stall {
            Some(Stall::NoMaterial) => "工程仓里没有填方材料，工程单位在等料",
            Some(Stall::DepotFull) => "工程仓满了，工程单位在等空位",
            None if done => "工程单位已完工",
            None => return Ok(()),
        };
        self.online.chat.tell(player, text.into())?;
        Ok(())
    }

    /// 前几种材料的名称与数量。
    pub(super) fn name_list(&self, short: &[(BlockId, u32)]) -> String {
        let items = self.players.registry();
        let name = |b: BlockId| {
            let block = self.catalog.block_names.get(b.0 as usize)?;
            let item = mw_sandbox::mapping::item_for_block(items, block)?;
            Some(items.get(items.id(&item)?).name.clone())
        };
        let text = |&(b, n): &(BlockId, u32)| format!("{}×{n}", name(b).unwrap_or_default());
        short.iter().take(3).map(text).collect::<Vec<_>>().join(" ")
    }
}
