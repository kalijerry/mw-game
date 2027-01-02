//! 站点向电网供能：视图实现 [`Generates`] 的站点各开一个燃料型电源端子。
//!
//! 每个推进段开始时把电源缓冲设成站点现有的能量，段末把电网用掉的量用 `burned 毫单位` 记回站点。
//! 能量只记在站点里，缓冲只是镜像，所以读档、拆装和切片都不会多出或丢掉能量。
//!
//! 不贴线缆、贴着光束链头的发生器改走光束（[`crate::site_beam`]）：端子开在链末端的中继上。

use crate::site_beam::{self, Hops, Path};
use crate::site_plan::{plans, spectacles};
use crate::{FactoryState, SiteHost};
use mw_machine::{SiteKind, SiteSpec};
use mw_power::SourceKind;
use mw_runtime::sites::power_link::{Conducts, Generates, BEAM_AXES};
use mw_runtime::sites::SiteViews;
use mw_world::spectacle::Spectacle;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 端子所有者名。
const OWNER: &str = "site_generation";
/// 发电站点的接口档位。
const TIER: u8 = 1;
/// 取用顺序：副产物先于烧正经燃料的发电机。
const PRIORITY: u8 = 2;

#[derive(Clone)]
pub(crate) struct Row {
    pub(crate) target: &'static str,
    pub(crate) pos: BlockPos,
    pub(crate) offer: u64,
    pub(crate) max: u64,
    pub(crate) crowd: Option<&'static str>,
}

/// 一个登记了供能的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct GenerationWatch {
    rows: fn(&SiteHost, &'static str) -> Vec<Row>,
    target: &'static str,
}

/// 一个登记了光束中继的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct BeamWatch {
    hops: fn(&SiteHost, &'static str) -> Hops,
    target: &'static str,
}

/// 一份能量从哪个站点出：目标、位置、这一路最多能出多少。
pub(crate) type Draw = (&'static str, BlockPos, u64);

/// 本段开着的一个电源端子。
pub(crate) struct Open {
    pub(crate) from: Vec<Draw>,
    pub(crate) path: Option<Path>,
    pub(crate) index: usize,
    pub(crate) offered: u64,
    /// 端子的最大功率，探测器拿它当线路上限。
    pub(crate) max: u64,
}

/// 本段开着的电源与光束。
#[derive(Default)]
pub(crate) struct Generation {
    open: Vec<Open>,
    hops: Hops,
    beam_target: &'static str,
    wired: bool,
    /// 画面上的光束。
    pub(crate) beams: Vec<(BlockPos, Spectacle)>,
}

/// 还没开成端子的一个电源。
pub(crate) struct Plan {
    pub(crate) pos: BlockPos,
    pub(crate) max: u64,
    pub(crate) offer: u64,
    pub(crate) from: Vec<Draw>,
    pub(crate) path: Option<Path>,
}

/// 流量占线路上限的 0 到 15。
fn comparator(flow: u64, cap: u64) -> u8 {
    (u128::from(flow.min(cap)) * 15 / u128::from(cap.max(1))) as u8
}

fn hops<V: Conducts + Send + Sync + 'static>(host: &SiteHost, _: &'static str) -> Hops {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Hops::new();
    };
    views
        .iter()
        .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), v.hop()))
        .collect()
}

fn rows<V: Generates + Send + Sync + 'static>(host: &SiteHost, target: &'static str) -> Vec<Row> {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter(|(_, v)| v.max_output() > 0)
        .map(|(p, v)| Row {
            target,
            pos: BlockPos::new(p.x, p.y, p.z),
            offer: v.offer_mu(),
            max: v.max_output(),
            crowd: v.crowd(),
        })
        .collect()
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）给电网供能。
    pub fn watch_generation<V: Generates + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.generators.push(GenerationWatch {
            rows: rows::<V>,
            target,
        });
    }

    /// 登记 `target` 站点（视图类型 `V`）为光束中继。
    pub fn watch_beams<V: Conducts + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.beams.push(BeamWatch {
            hops: hops::<V>,
            target,
        });
    }

    fn generator_rows(&self) -> Vec<Row> {
        self.generators
            .iter()
            .flat_map(|w| (w.rows)(self, w.target))
            .collect()
    }
}

impl FactoryState {
    /// 推进前按站点现状开电源、装缓冲。
    pub(crate) fn sync_site_generation(&mut self) {
        self.generation.open.clear();
        self.generation.beams.clear();
        let Some(sites) = self.sites.as_ref().filter(|s| !s.is_idle()) else {
            return;
        };
        let rows = sites.generator_rows();
        let mut relays = Hops::new();
        for w in &sites.beams {
            relays.extend((w.hops)(sites, w.target));
            self.generation.beam_target = w.target;
        }
        if rows.is_empty() && relays.is_empty() && !self.generation.wired {
            return;
        }
        let factory = &mut self.industry.shop.factory;
        let cabled = |p: BlockPos| {
            BEAM_AXES
                .iter()
                .any(|&d| factory.cable_node(p.offset(d)).is_some())
        };
        let plans = plans(&rows, &relays, cabled);
        self.generation.wired = !plans.is_empty();
        let want: Vec<(BlockPos, SiteSpec)> = plans
            .iter()
            .map(|p| {
                let kind = SiteKind::Source {
                    kind: SourceKind::Fuel,
                    max_output: p.max,
                };
                let spec = SiteSpec {
                    tier: TIER,
                    width: 1,
                    priority: PRIORITY,
                    kind,
                };
                (p.pos, spec)
            })
            .collect();
        factory.set_site_terminals_for(OWNER, &want);
        for p in plans {
            let Some(index) = factory.power.site_source(p.pos) else {
                continue;
            };
            let grid = factory.plant.grid_mut();
            grid.take_fuel(index);
            grid.add_fuel(index, p.offer);
            self.generation.open.push(Open {
                from: p.from,
                path: p.path,
                index,
                offered: p.offer,
                max: p.max,
            });
        }
        self.generation.beams = spectacles(&relays, &self.generation.open);
        self.generation.hops = relays;
    }

    /// 电网结算后把用掉的能量记回站点，光束沿途的损耗余数记回各中继。
    pub(crate) fn apply_site_generation(&mut self, dt_ms: u64) -> Result<(), String> {
        let Some(sites) = self.sites.as_mut().filter(|s| !s.is_idle()) else {
            return Ok(());
        };
        let grid = self.industry.shop.factory.plant.grid();
        let before = self.generation.hops.clone();
        let mut burned: BTreeMap<BlockPos, (&'static str, u64)> = BTreeMap::new();
        // 各中继这一段经过的读数：按末端实际用掉的功率占线路上限算。
        let mut read: BTreeMap<BlockPos, u8> = BTreeMap::new();
        for open in &self.generation.open {
            let mut used = open.offered.saturating_sub(grid.fuel(open.index));
            if let Some(path) = &open.path {
                let level = comparator(used / dt_ms.max(1), open.max);
                for &relay in &path.relays {
                    let seen = read.entry(relay).or_default();
                    *seen = (*seen).max(level);
                }
                used = site_beam::draw(used, path, &mut self.generation.hops);
            }
            for &(target, pos, most) in &open.from {
                let take = used.min(most);
                used -= take;
                if take > 0 {
                    burned.entry(pos).or_insert((target, 0)).1 += take;
                }
            }
        }
        for (pos, (target, mu)) in burned {
            sites.command(target, "burned", pos, &mu.to_string())?;
        }
        for (&pos, hop) in &self.generation.hops {
            let level = read.get(&pos).copied().unwrap_or(0);
            if hop.meter.is_some_and(|m| m != level) && dt_ms > 0 {
                let target = self.generation.beam_target;
                sites.command(target, "level", pos, &level.to_string())?;
            }
            if before.get(&pos).is_some_and(|b| b.carry != hop.carry) {
                let target = self.generation.beam_target;
                sites.command(target, "carry", pos, &hop.carry.to_string())?;
            }
        }
        Ok(())
    }
}
