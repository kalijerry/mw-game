//! 农耕宿主的规则：开垦、种植、收获、拆除与每步推进。单机与服务端共用这一份。
//! 宿主只负责把结果写回自己的世界：方块、掉落与背包。这里不碰世界的写入。

use super::book::WaterBook;
use super::crops::field_table;
use super::light::has_adjacent_water;
use super::sapling::Saplings;
use super::save::{decode, encode};
use super::save_extras::Extras;
use super::site::{block_of, pos_of, rain_window, SharedSite};
use super::water::{source_changed, water_changes, Grid, WaterChanges};
use super::wild_plant::WildPlants;
use crate::{CellView, FarmModule, FarmSystem, Pos};
use mw_runtime::local::Interval;
use mw_world::environment::{EnvironmentView, WeatherRegistry};
use mw_world::{BlockPos, ChunkPos, Coord, Precipitation, WorldEvent};
use mw_worldgen::water_tone::precipitation_at;
use std::collections::{BTreeMap, BTreeSet};
mod step_in;

/// 一次步进或交互时宿主给出的环境读数。
#[derive(Clone, Copy)]
pub struct Env<'a> {
    /// 世界种子，决定格网气候与自然天气。
    pub seed: i64,
    /// 天气表。
    pub weather: &'a WeatherRegistry,
    /// 当前环境。
    pub view: &'a EnvironmentView,
}

/// 拆除或收获作物方块的掉落；种类由 [`FarmHost::crop_at`] 或方块名给出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CropDrops {
    /// 收获物件数。
    pub produce: u32,
    /// 种子件数。
    pub seeds: u32,
}

/// 构造一个空的农田系统，加载内置小麦品种表。
pub fn empty_farm(site: &SharedSite) -> FarmSystem {
    let crops = field_table();
    FarmModule::system_with(0, crops).with_site(std::sync::Arc::new(site.clone()))
}

/// 一帧推进后宿主要补做的事。
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stepped {
    /// 本步是否有推进或重采样。
    pub ran: bool,
    /// 阶段变化或重采样过的植株位置，宿主按当前阶段同步作物方块。
    pub sync: Vec<(BlockPos, u8)>,
    /// 到期的树苗位置与种植时刻（作为树形变化盐值），宿主核对后长成树。
    pub grow: Vec<(BlockPos, u64)>,
    /// 到期的自然植物根部位置，宿主调用 [`FarmHost::wild_step`] 核对并生长。
    pub wild_grow: Vec<BlockPos>,
}

/// 农耕宿主：模块状态、现场读数与水源缓存放在一起，交互前可整体克隆成草稿。
#[derive(Clone)]
pub struct FarmHost {
    pub(super) farm: FarmSystem,
    pub(super) site: SharedSite,
    pub(super) book: WaterBook,
    pub(super) saplings: Saplings,
    pub(super) wild_plants: WildPlants,
    /// 各耕地上次收获的作物和连续收获次数。
    pub(super) history: super::save_extras::History,
    /// 上次采蜂的时刻。
    pub(super) scooped: BTreeMap<BlockPos, u64>,
}

impl Default for FarmHost {
    fn default() -> Self {
        Self::new()
    }
}

fn is_raining_at(env: Env<'_>, pos: BlockPos, now: u64) -> bool {
    let kind = precipitation_at(env.seed, pos.x, pos.z);
    if kind.at_height(pos.y) != Precipitation::Rain {
        return false;
    }
    rain_window(env.weather, env.seed, env.view, now).0
}

impl FarmHost {
    /// 创建空的农田宿主。
    pub fn new() -> Self {
        let site = SharedSite::new();
        Self {
            farm: empty_farm(&site),
            site,
            book: WaterBook::default(),
            saplings: Saplings::default(),
            wild_plants: WildPlants::default(),
            history: BTreeMap::new(),
            scooped: BTreeMap::new(),
        }
    }

    /// 读入 `farm_plots` 域；没有该域则回到空状态。读入的地块要等下次采样才就绪。
    pub fn load(&mut self, bytes: Option<&[u8]>) -> Result<(), String> {
        self.book = WaterBook::default();
        self.saplings = Saplings::default();
        self.wild_plants = WildPlants::default();
        self.site.clear();
        self.scooped.clear();
        self.history.clear();
        let fresh = empty_farm(&self.site);
        let Some(bytes) = bytes else {
            self.farm = fresh;
            return Ok(());
        };
        let saved = decode(bytes, &fresh)?;
        self.saplings = saved.saplings;
        self.wild_plants = saved.wild_plants;
        self.farm = saved.farm;
        self.book.cache = saved.cache;
        self.history = saved.extras.history;
        self.scooped = saved.extras.scooped.into_iter().collect();
        for (pos, until) in saved.extras.watered {
            self.site.set_watered(pos, until);
        }
        for pos in self.farm.cells() {
            self.book.dirty.insert(block_of(pos).chunk());
        }
        Ok(())
    }

    /// `farm_plots` 域的字节。
    pub fn save(&self) -> Vec<u8> {
        encode(
            &self.farm,
            &self.book.cache,
            &self.saplings,
            &self.wild_plants,
            &Extras {
                history: self.history.clone(),
                watered: self.site.watered(),
                scooped: self.scooped.iter().map(|(p, at)| (*p, *at)).collect(),
            },
        )
    }

    /// 某格的耕地视图，不推进时间。
    pub fn cell(&self, pos: BlockPos) -> Option<CellView> {
        self.farm.cell_at(pos_of(pos))
    }

    /// 是否既没有耕地，也没有树苗或自然植物。
    pub fn is_empty(&self) -> bool {
        self.farm.cells().is_empty() && self.saplings.0.is_empty() && self.wild_plants.0.is_empty()
    }

    /// 换掉仪式等划出的保湿区域，下一步推进生效。
    pub fn set_wet_zones(&mut self, zones: Vec<([Coord; 3], u32)>) {
        self.site.set_wet_zones(zones);
    }

    /// 换掉仪式等划出的丰收区域。
    pub fn set_bounty_zones(&mut self, zones: Vec<([Coord; 3], u32)>) {
        self.site.set_bounty_zones(zones);
    }

    /// 标记区块的灌溉范围可能变了（区块载入、水的增减）。
    pub fn mark_dirty(&mut self, chunk: ChunkPos) {
        self.book.dirty.insert(chunk);
    }

    pub(super) fn run(&mut self, now: u64, line: String) -> bool {
        self.farm.run(now, &line).is_ok()
    }

    /// 一帧推进：采样水源与光照、推进农田/树苗，并列出到期自然植物。
    pub fn step(
        &mut self,
        grid: &dyn Grid,
        env: Env<'_>,
        events: &[WorldEvent],
        time: Interval,
    ) -> Stepped {
        self.step_in(grid, env, events, time, &|_| true)
    }
}
