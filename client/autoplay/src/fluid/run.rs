//! 照版面搭线、投料、等成品、拆线。版面见 [`super::layout`]。

use super::layout::INLET_COVER;
use super::layout::{Layout, FREE_SOURCE};
use super::reactor::{self, CATALYST, ITEM_OUT};
use super::{drive, Plan, Stage, SHORE_PUMP};
use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::Way;
use crate::power::station_tier;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 按估计时间的几倍等成品。
const PATIENCE: f64 = 6.0;

impl Bot {
    pub(super) fn lay_and_run(
        &mut self,
        line: &Plan,
        (counts, side): (&[u32], &[u32]),
        w: &Way,
        depth: u32,
    ) -> Result<(), Stuck> {
        let mut plan = self.layout(line);
        plan.taps = self.taps(line, &plan);
        let steam = plan.boiler.is_some();
        let mut need: BTreeMap<&str, u32> = BTreeMap::new();
        for (k, _) in &plan.pieces {
            *need.entry(k.as_str()).or_default() += 1;
        }
        for link in &plan.links {
            *need.entry(INLET_COVER).or_default() += 1 + u32::from(link.outlet > 1);
        }
        let covers =
            plan.vents.iter().filter(|v| v.1 > 1).count() + plan.taps.len() + plan.covers.len();
        let covers = covers as u32;
        if covers > 0 {
            *need.entry(INLET_COVER).or_default() += covers;
        }
        let beside = line.side_stages();
        let stages: Vec<&Stage> = beside.chain(&line.main).collect();
        let counts: Vec<u32> = side.iter().chain(counts).copied().collect();
        let furnace = plan.is_furnace();
        if furnace {
            for (s, &n) in stages.iter().zip(&counts) {
                if reactor::is_reactor(&s.machine) {
                    *need.entry(CATALYST).or_default() += reactor::catalyst_need(n);
                }
            }
        }
        let need: Vec<(String, u32)> = need.into_iter().map(|(k, n)| (k.to_owned(), n)).collect();
        self.supply(&need, 1, depth)?;
        let wet = stages.iter().any(|s| is_vein_pump(&s.machine));
        let pumps = plan.pieces.iter().filter(|p| p.0 == SHORE_PUMP).count() as u32;
        let laid = self.fill_buckets(pumps).and_then(|()| {
            if steam {
                self.supply(&[(drive::FUEL.to_owned(), drive::FUEL_LOT)], 1, depth)?;
                self.release(drive::FUEL, drive::FUEL_LOT);
            }
            self.sneaking = furnace;
            let laid = self.lay(&plan, wet);
            self.sneaking = false;
            laid
        });
        for (k, n) in &need {
            self.release(k, *n);
        }
        let origin = laid?;
        let fired = match plan.boiler {
            Some(at) => self.fire(origin.offset(at)),
            None => Ok(()),
        };
        let made = fired.and_then(|()| self.work_line(origin, &plan, &stages, &counts, w, depth));
        if self.diary.loud {
            if let Err(e) = &made {
                eprintln!("    流体线提前退出（准备拆线）：{e}");
            }
        }
        self.claim(origin, &plan, false);
        let cleared = self.tear_down(origin, &plan.pieces);
        made.and(cleared)
    }

    fn work_line(
        &mut self,
        origin: BlockPos,
        plan: &Layout,
        line: &[&Stage],
        counts: &[u32],
        w: &Way,
        depth: u32,
    ) -> Result<(), Stuck> {
        let steam = plan.boiler.is_some();
        let at: Vec<BlockPos> = plan.homes.iter().map(|&h| origin.offset(h)).collect();
        let bigs: Vec<bool> = line
            .iter()
            .map(|s| {
                steam || reactor::is_reactor(&s.machine) || self.footprint(&s.machine).len() > 1
            })
            .collect();
        for (stage, &pos) in line.iter().zip(&at).filter(|_| !steam) {
            self.power_up(origin, plan, pos, &stage.machine, depth)?;
        }
        let target = *at.last().ok_or("流体线是空的")?;
        let last = line.len() - 1;
        let big_target = bigs[last];
        self.attend(target, big_target)?;
        if reactor::is_reactor(line[last].machine.as_str()) {
            self.choose_stage(target, line[last])?;
        } else {
            self.choose(target, w, &line[last].items)?;
        }
        for ((stage, &pos), &big) in line.iter().zip(&at).zip(&bigs).take(last) {
            self.attend(pos, big)?;
            self.choose_stage(pos, stage)?;
        }
        for (((stage, &pos), &n), &big) in line.iter().zip(&at).zip(counts).zip(&bigs) {
            for (k, c) in &stage.items {
                self.load_stage(pos, k, c * n, big)?;
            }
            if reactor::is_reactor(&stage.machine) {
                self.load_catalyst(pos, n)?;
            }
        }
        let lots = counts[last];
        let furnace = plan.is_furnace();
        let tray = match reactor::is_reactor(&line[last].machine) {
            true => target.offset(ITEM_OUT),
            false => target,
        };
        let product = &line[last].product;
        let want = line[last].out * lots;
        let mut most = w.secs * f64::from(lots) * PATIENCE + 60.0;
        if steam {
            most = drive::patience(most, line.len());
        }
        if furnace {
            let total = reactor::stage_wait_secs(line, counts) * PATIENCE + 60.0;
            most = most.max(total) + reactor::WARM_UP;
        }
        self.attend(target, big_target)?;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let mut spent = 0.0;
        let made = loop {
            self.wait(2.0);
            spent += 2.0;
            let out = self.window(tray).map_or(0, |window| {
                let ours = window.outputs.iter().filter(|(k, _)| k == product);
                ours.map(|(_, n)| *n).sum::<u32>()
            });
            if out >= want {
                break Ok(());
            }
            if spent >= most || self.late() {
                break Err(format!(
                    "流体线等了 {spent:.0} 秒只出 {out}/{want} 件 {product}"
                ));
            }
            if (spent as u32).is_multiple_of(20) {
                for &pos in at.iter().filter(|_| !steam) {
                    self.stoke(pos, depth)?;
                }
            }
        };
        self.diary.doing = was;
        let made = made.map_err(|e| {
            let states: Vec<String> = line
                .iter()
                .zip(&at)
                .map(|(s, &p)| format!("{}：{}", s.machine, self.line_state(p)))
                .collect();
            let msg = format!("{e}。{}", states.join("；"));
            if self.diary.loud {
                eprintln!("    流体线失败：{msg}");
            }
            msg
        });
        self.attend(target, big_target)?;
        self.collect(tray)?;
        for ((stage, &pos), &big) in line.iter().zip(&at).zip(&bigs) {
            if reactor::is_reactor(&stage.machine) {
                self.cleanup_reactor(pos);
            }
            self.attend(pos, big)?;
            let done = self.collect(pos).and_then(|()| self.unload(pos));
            if pos == target || !big {
                done?;
            }
        }
        made
    }

    /// 点中这一级的配方。先按产物、固体料和流体进料精确匹配，匹配不到再退回按缺料试探。
    fn choose_stage(&mut self, at: BlockPos, stage: &Stage) -> Result<(), Stuck> {
        let Some(window) = self.window(at) else {
            return Ok(());
        };
        if let Some(id) = reactor::match_stage_recipe(&window.recipes, stage) {
            if window.choice != Some(id) {
                self.set_recipe(at, id)?;
                self.wait(0.5);
            }
            return Ok(());
        }
        let solid = stage.items.len();
        if solid == 0 {
            return Ok(());
        }
        let fits: Vec<u32> = window
            .recipes
            .iter()
            .filter(|r| r.inputs.len() == solid)
            .filter(|r| {
                let mine = |k: &String| stage.items.iter().any(|(i, _)| i == k);
                r.inputs.iter().all(|(k, _)| mine(k))
            })
            .map(|r| r.id)
            .collect();
        for id in fits {
            self.set_recipe(at, id)?;
            self.wait(1.0);
            let right = self.window(at).is_some_and(|w| {
                let known = w.missing.iter().all(|m| stage.inputs.contains(&m.key));
                known && !w.missing.is_empty()
            });
            if right {
                break;
            }
        }
        Ok(())
    }

    /// 电源调到机器的档，发电机添燃料。
    fn power_up(
        &mut self,
        origin: BlockPos,
        plan: &Layout,
        machine: BlockPos,
        key: &str,
        depth: u32,
    ) -> Result<(), Stuck> {
        let south = if machine.z < origin.z { -1 } else { 1 };
        let mapped = plan
            .sources
            .iter()
            .find(|(h, _)| origin.offset(*h) == machine)
            .map(|(_, s)| origin.offset(*s));
        let found = mapped
            .into_iter()
            .chain((1..=4).map(|step| machine.offset([0, 0, south * step])))
            .find(|&p| crate::rigs::strip_ns(self.name(p)) == FREE_SOURCE);
        if let Some(p) = found {
            let clicks = (station_tier(key) + 4) % 8;
            self.face(p)?;
            for _ in 0..clicks {
                self.use_block(p)?;
            }
            return Ok(());
        }
        self.stoke(machine, depth)
    }

    fn attend(&mut self, at: BlockPos, north: bool) -> Result<(), Stuck> {
        match north {
            true => {
                let north = self.go_north(at);
                self.face(at).or(north)
            }
            false => self.face(at),
        }
    }

    fn load_stage(&mut self, at: BlockPos, key: &str, n: u32, big: bool) -> Result<(), Stuck> {
        self.attend(at, big)?;
        if big {
            return self.insert(at, key, n);
        }
        if self.feed(at, key, n).is_ok() || self.insert(at, key, n).is_ok() {
            return Ok(());
        }
        let above = at.offset([0, 1, 0]);
        let _ = self.go(crate::path::mid(above), &move |_, p| p == above);
        self.insert(at, key, n)
    }

    fn line_state(&mut self, at: BlockPos) -> String {
        let Some(w) = self.window(at) else {
            return "没有窗口".into();
        };
        let tanks: Vec<_> = w.tanks.iter().map(|t| (&t.fluid, t.amount)).collect();
        let status = self.game.window_status(&w, &self.items);
        format!("进{:?} 罐{tanks:?} {status}", w.inputs)
    }
}

/// 抽地下水脉的取水机：要装在水脉上。
fn is_vein_pump(machine: &str) -> bool {
    machine.starts_with("water_pump") && machine != SHORE_PUMP
}
