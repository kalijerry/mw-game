//! 照版面搭线、投料、等成品、拆线。版面见 [`super::layout`]。

use super::layout::INLET_COVER;
use super::layout::{Layout, FREE_SOURCE};
use super::reactor::{self, CATALYST, ITEM_OUT, SUPPLY};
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
        let covers = plan.vents.iter().filter(|v| v.1 > 1).count() + plan.taps.len();
        let covers = covers as u32;
        if covers > 0 {
            *need.entry(INLET_COVER).or_default() += covers;
        }
        let furnace = plan.is_furnace();
        if furnace {
            *need.entry(CATALYST).or_default() += 1;
        }
        let need: Vec<(String, u32)> = need.into_iter().map(|(k, n)| (k.to_owned(), n)).collect();
        self.supply(&need, 1, depth)?;
        // 支线在前：源头先投料。顺序和版面里的主格一致。
        let beside = line.side_stages();
        let stages: Vec<&Stage> = beside.chain(&line.main).collect();
        let counts: Vec<u32> = side.iter().chain(counts).copied().collect();
        let wet = stages.iter().any(|s| is_vein_pump(&s.machine));
        let pumps = plan.pieces.iter().filter(|p| p.0 == SHORE_PUMP).count() as u32;
        let laid = self.fill_buckets(pumps).and_then(|()| {
            if steam {
                self.supply(&[(drive::FUEL.to_owned(), drive::FUEL_LOT)], 1, depth)?;
                self.release(drive::FUEL, drive::FUEL_LOT);
            }
            // 炉体各块右键会开窗口：蹲着摆。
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
        for (stage, &pos) in line.iter().zip(&at).filter(|_| !steam) {
            self.power_up(origin, pos, &stage.machine, depth)?;
        }
        let target = *at.last().ok_or("流体线是空的")?;
        let last = line.len() - 1;
        // 先点好成品，再从源头往下投料。
        let big_target = steam || self.footprint(&line[last].machine).len() > 1;
        self.attend(target, big_target)?;
        self.choose(target, w, &line[last].items)?;
        // 前面几级同一台机器也有好几种做法，不点上它会照默认的那种缺料干等。
        for (stage, &pos) in line.iter().zip(&at).take(last) {
            let big = steam || self.footprint(&stage.machine).len() > 1;
            self.attend(pos, big)?;
            self.choose_stage(pos, stage)?;
        }
        for ((stage, &pos), n) in line.iter().zip(&at).zip(counts) {
            let big = steam || self.footprint(&stage.machine).len() > 1;
            for (k, c) in &stage.items {
                self.load_stage(pos, k, c * n, big)?;
            }
        }
        let lots = counts[last];
        // 反应炉：耗材口先塞催化剂，成品从出料口取。
        let furnace = plan.is_furnace();
        if furnace {
            self.insert(target.offset(SUPPLY), CATALYST, 1)?;
        }
        let tray = match furnace {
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
            most += reactor::WARM_UP;
        }
        // 版面长了，投完料可能离末级很远；开窗要够得着。
        let big = steam || self.footprint(&line[last].machine).len() > 1;
        self.attend(target, big)?;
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
            format!("{e}。{}", states.join("；"))
        });
        self.attend(target, big)?;
        self.collect(tray)?;
        if furnace {
            // 没用掉的催化剂拿回来。
            self.unload(target.offset(SUPPLY))?;
        }
        for (stage, &pos) in line.iter().zip(&at) {
            let big = steam || self.footprint(&stage.machine).len() > 1;
            self.attend(pos, big)?;
            let done = self.collect(pos).and_then(|()| self.unload(pos));
            // 支线整机的主格可能四面被自己和电挡着：剩料拆机时一起收回，不算失败。
            if pos == target || !big {
                done?;
            }
        }
        made
    }

    /// 点中这一级的配方。窗口里只列固体进出料，投料相同的几条要逐条点上，看机器说缺什么。
    fn choose_stage(&mut self, at: BlockPos, stage: &Stage) -> Result<(), Stuck> {
        let Some(window) = self.window(at) else {
            return Ok(());
        };
        let solid = stage.items.len();
        // 纯流体的级进什么就做什么；这时乱点反而会停在别的配方上。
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
        machine: BlockPos,
        key: &str,
        depth: u32,
    ) -> Result<(), Stuck> {
        // 支线的电往北接，主线往南。
        let south = if machine.z < origin.z { -1 } else { 1 };
        for p in (1..=4).map(|step| machine.offset([0, 0, south * step])) {
            if crate::rigs::strip_ns(self.name(p)) == FREE_SOURCE {
                // 默认四档，右键一下升一档，八档一圈。
                let clicks = (station_tier(key) + 4) % 8;
                self.face(p)?;
                for _ in 0..clicks {
                    self.use_block(p)?;
                }
                return Ok(());
            }
        }
        self.stoke(machine, depth)
    }

    /// 右键放料，放不进去的走窗口。
    /// 走到能开这台机器窗口的地方。整机走到它北面：正面朝着这边，也不会钻进机器和传动中间。
    fn attend(&mut self, at: BlockPos, north: bool) -> Result<(), Stuck> {
        match north {
            true => {
                // 北面被支线占着时站过去也看不见：再就近找个看得见的地方。
                let north = self.go_north(at);
                self.face(at).or(north)
            }
            false => self.face(at),
        }
    }

    fn load_stage(&mut self, at: BlockPos, key: &str, n: u32, big: bool) -> Result<(), Stuck> {
        self.attend(at, big)?;
        // 整机的主格常被别的格挡着，点不上，直接从窗口放。
        if big {
            return self.insert(at, key, n);
        }
        if self.feed(at, key, n).is_ok() || self.insert(at, key, n).is_ok() {
            return Ok(());
        }
        // 从旁边看过去被细管半挡着时服务端不认：站到机器顶上往下点。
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
