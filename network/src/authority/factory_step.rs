//! 每刻推进工厂线：把地形快照与修订交给 [`super::factory::FactoryHost`]。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_worldgen::water_tone::{climate_band_at, precipitation_at};
use std::sync::Arc;

/// 工厂外观写入地形的世界写者编号。
pub(super) const FACTORY_WRITER: u64 = crate::authority::writers::FACTORY;
/// 世界账本按写者与操作号去重。退货按掉落域修订编号，不能与按地形修订编号的外观共用写者。
pub(super) const RETURN_WRITER: u64 = crate::authority::writers::RETURNS;

/// 开服登记工厂区块时一批的块数。常驻数最多比上限多出这么多。
const RESUME_BATCH: usize = 8192;

/// 能拉畜力转盘的牲口。
const DRAUGHT: [&str; 2] = ["base:animal_dairy", "base:animal_fleece"];

impl AuthorityState {
    /// 当前维度的工厂线推进；没有装配工厂时什么也不做。
    pub(super) fn step_factory(&mut self) -> Result<()> {
        if self.factory.is_none() {
            return Ok(());
        }
        self.step_factory_slice()?;
        self.sync_current()?;
        self.sync_forge_decks();
        self.check_factory_victory();
        self.check_magic_victory();
        self.land_factory_drop()?;
        self.land_torn_machines();
        self.land_factory_looks();
        self.land_contract_builds()?;
        super::quest::made::sample(self);
        self.report_rail();
        Ok(())
    }

    /// 铁路跨线卸下的货记给在线的每支队伍。
    fn report_rail(&mut self) {
        let Some(host) = &mut self.factory else {
            return;
        };
        for (key, n) in host.take_rail_signals() {
            super::quest::watch::signal_online(self, &key, n);
        }
    }

    /// 跨拍时也先推进物流和箱子修订，与重放顺序一致。退货和外观仍只在世界刻末提交。
    pub(super) fn step_factory_slice(&mut self) -> Result<()> {
        self.sync_aboard()?;
        self.catch_up_port_furnaces(self.world.now_ms());
        let snap = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        let now = self.world.now_ms();
        let weather = mw_world::environment::WeatherRegistry::new();
        let raining = self.wildlife.environment().view(&weather).precipitation >= 50;
        let (seed, main) = (self.wildlife.seed() as i64, self.route.cur_dim.is_main());
        // 拉得动转盘的只有大牲口。
        let animals: Vec<mw_world::BlockPos> = self
            .wildlife
            .active_of_any(&DRAUGHT)
            .into_iter()
            .map(|(_, pose)| {
                let [x, y, z] = pose.pos_mm.map(|mm| mm.div_euclid(1_000));
                mw_world::BlockPos { x, y, z }
            })
            .collect();
        match self.dim.factory.as_mut() {
            Some(f) => {
                f.report_animals(&animals);
                let at = move |p: mw_world::BlockPos| {
                    if !main {
                        return mw_world::Precipitation::Rain;
                    }
                    let kind = precipitation_at(seed, p.x, p.z);
                    kind.at_height(p.y)
                };
                f.report_weather(raining, Arc::new(at));
                f.report_climate(Arc::new(move |p: mw_world::BlockPos| {
                    if !main {
                        return (2, 1);
                    }
                    climate_band_at(seed, p.x, p.z)
                }));
                for pos in f.furnaces_to_catch_up() {
                    self.dim.chests.catch_up(pos, now);
                }
                f.bind_playing_jukeboxes(self.dim.chests.jukebox.playing_cells());
                if f.step_chests(
                    snap,
                    &self.dim.chunk_revs,
                    now,
                    &mut self.dim.chests.containers,
                )? {
                    self.chests.mark_external();
                }
            }
            None => return Ok(()),
        }
        self.keep_adrift();
        self.step_vacuum()
    }

    /// 崩溃重放用：把各维度的工厂推进到 `ms`。工厂钟只前进，早于工厂钟的时间点什么也不做。
    /// 推进只重建退货队列。实际落地由日志重做，旧日志未落地的货物随现场运行继续提交。
    pub(super) fn replay_factory_to(&mut self, ms: u64) -> Result<()> {
        self.advance_factory_quiet(ms)?;
        for dim in self.extra_dims() {
            self.in_dim(&dim, |st| st.advance_factory_quiet(ms))??;
        }
        Ok(())
    }

    /// 仅在日志已跨过接口补算窗口时调用。没有接口的工厂仍一次推进至下条操作。
    pub(super) fn replay_port_beat(&mut self, beat: u64) -> Result<()> {
        self.advance_ports_quiet(beat)?;
        for dim in self.extra_dims() {
            self.in_dim(&dim, |st| st.advance_ports_quiet(beat))??;
        }
        Ok(())
    }

    fn advance_ports_quiet(&mut self, beat: u64) -> Result<()> {
        let Some(f) = self.factory.as_ref().filter(|f| f.clock_ms() < beat) else {
            return Ok(());
        };
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        if f.port_mirror_stale(snap.log.end()) {
            self.sync_factory()?;
        }
        if self.factory.as_mut().is_some_and(|f| f.has_vault_ports()) {
            self.advance_factory_quiet(beat)?;
        }
        Ok(())
    }

    /// 库网口挨着的熔炉补算到 `ms`，口搬走和送进的东西才按现在的燃烧状态算。
    fn catch_up_port_furnaces(&mut self, ms: u64) {
        let near = self.factory.as_mut().map(|f| f.vault_port_neighbors());
        for pos in near.into_iter().flatten() {
            self.chests.catch_up(pos, ms);
        }
    }

    fn advance_factory_quiet(&mut self, ms: u64) -> Result<()> {
        self.catch_up_port_furnaces(ms);
        if self.factory.as_ref().is_none_or(|f| ms <= f.clock_ms()) {
            return Ok(());
        }
        self.sync_aboard()?;
        let Some(f) = self.dim.factory.as_mut() else {
            return Ok(());
        };
        let snap = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        for pos in f.furnaces_to_catch_up() {
            self.dim.chests.catch_up(pos, ms);
        }
        f.bind_playing_jukeboxes(self.dim.chests.jukebox.playing_cells());
        let changed = f.step_chests(
            snap,
            &self.dim.chunk_revs,
            ms,
            &mut self.dim.chests.containers,
        )?;
        f.replay_pulses();
        if changed {
            self.chests.mark_external();
        }
        self.keep_adrift();
        Ok(())
    }

    /// 有工厂线时按游戏时间追加心跳，让崩溃重放知道工厂至少推进到了哪里。没有交接日志什么也不做。
    pub(super) fn beat_journal(&mut self) -> Result<()> {
        if self.factory.is_none() {
            return Ok(());
        }
        let now = self.world.now_ms();
        match self.storage.handoff.as_mut() {
            Some(log) => log.beat(now),
            None => Ok(()),
        }
    }

    /// 开服后把存档里记着的含工厂方块的区块登记为常驻，再同步镜像。区块读不出来只记一行，不挡开服。
    /// 一次同步要过一遍全厂，所以一大批同步一次。同步之前这批不淘汰，免得没进镜像就被丢掉。
    pub(super) fn resume_factory_chunks(&mut self) -> Result<usize> {
        let Some(list) = self.factory.as_mut().map(|f| f.take_resume()) else {
            return Ok(0);
        };
        let started = std::time::Instant::now();
        let mut loaded = 0;
        for batch in list.chunks(RESUME_BATCH) {
            loaded += self.ensure_resident_over(batch)?;
            self.sync_factory()?;
            if let Some(&last) = batch.last() {
                self.trim_resident(last)?;
            }
        }
        if list.is_empty() {
            self.sync_factory()?;
        }
        if !list.is_empty() {
            eprintln!(
                "mw-network: 工厂区块 {loaded}/{} 个已登记为常驻，用时 {:?}",
                list.len(),
                started.elapsed()
            );
        }
        Ok(loaded)
    }

    /// 按当前世界同步当前维度的工厂镜像，不推进时间。崩溃重放工厂记录之前调用：
    /// 机器要先登记，差量才落得下。没有工厂线什么也不做。
    pub(super) fn sync_factory(&mut self) -> Result<()> {
        self.sync_factory_ground()?;
        self.sync_aboard()
    }

    /// 同上，只看地形。载具上的方块正改到一半时用。
    pub(super) fn sync_factory_ground(&mut self) -> Result<()> {
        let Some(host) = self.dim.factory.as_mut() else {
            return Ok(());
        };
        let snap = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        host.bind_locks(&self.dim.chests.containers.locks);
        if host.sync_world_with(snap, &self.dim.chunk_revs, &mut self.dim.chests.containers) {
            self.chests.mark_external();
        }
        self.keep_adrift();
        Ok(())
    }
}
