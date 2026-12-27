//! 在世界里摆线、投料、等成品、拆线。
//!
//! 版面（俯视）：机器在 z=0 上每隔一格一台，中间是流体管；管里默认从坐标小的一端流向大的
//! 一端，所以源头在西头。每台机器往南单独接一列电，列和列不挨着，各档机器互不过压。

use super::Stage;
use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::Way;
use crate::power::{cable_for_tier, station_tier, wire_line_for};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 找空地时离脚下最远几格。
const REACH: i32 = 8;
/// 按估计时间的几倍等成品。
const PATIENCE: f64 = 6.0;
/// 作弊开局才有的电源。
const FREE_SOURCE: &str = "creative_source";

/// 要摆的一件：物品键和相对西头机器的位置。
type Piece = (String, [i32; 3]);

impl Bot {
    /// 每台机器身后那一列电，从贴着机器的那格往外数。
    fn column(&self, machine: &str) -> Vec<&'static str> {
        if self.free(FREE_SOURCE) > 0 {
            return vec![cable_for_tier(station_tier(machine)), FREE_SOURCE];
        }
        wire_line_for(machine)
    }

    fn pieces(&self, line: &[Stage]) -> Vec<Piece> {
        let mut out = Vec::new();
        for (x, stage) in (0..).step_by(2).zip(line) {
            if x > 0 {
                out.push(("fluid_pipe".to_owned(), [x - 1, 0, 0]));
            }
            out.push((stage.machine.clone(), [x, 0, 0]));
            for (z, key) in (1..).zip(self.column(&stage.machine)) {
                out.push((key.to_owned(), [x, 0, z]));
            }
        }
        out
    }

    pub(super) fn lay_and_run(
        &mut self,
        line: &[Stage],
        counts: &[u32],
        w: &Way,
        depth: u32,
    ) -> Result<(), Stuck> {
        let pieces = self.pieces(line);
        let mut need: BTreeMap<&str, u32> = BTreeMap::new();
        for (k, _) in &pieces {
            *need.entry(k.as_str()).or_default() += 1;
        }
        let need: Vec<(String, u32)> = need.into_iter().map(|(k, n)| (k.to_owned(), n)).collect();
        self.supply(&need, 1, depth)?;
        let wet = line.first().is_some_and(|s| is_pump(&s.machine));
        let laid = self.lay(&pieces, wet);
        for (k, n) in &need {
            self.release(k, *n);
        }
        let (origin, placed) = laid?;
        let made = self.work_line(origin, line, counts, w, depth);
        let cleared = self.tear_down(origin, &pieces[..placed]);
        made.and(cleared)
    }

    /// 找地方把整条线摆下，返回西头机器的位置和摆了几件。
    fn lay(&mut self, pieces: &[Piece], wet: bool) -> Result<(BlockPos, usize), Stuck> {
        let origin = if wet {
            // 水泵要装在地下水脉上：走过去，就在身边开线。
            self.go_to_wells(&[[2, 2]], self.seed)?;
            self.cell().offset([2, 0, 2])
        } else {
            self.flat_spot(pieces)?
        };
        let cells: Vec<BlockPos> = pieces.iter().map(|p| origin.offset(p.1)).collect();
        self.level(&cells)?;
        for (i, (item, d)) in pieces.iter().enumerate() {
            if let Err(e) = self.place_firmly(item, origin.offset(*d)) {
                self.tear_down(origin, &pieces[..i])?;
                return Err(format!("搭流体线摆 {item}：{e}"));
            }
        }
        Ok((origin, pieces.len()))
    }

    /// 身边一块地面齐整、没有水也没有自己东西的地方。
    fn flat_spot(&mut self, pieces: &[Piece]) -> Result<BlockPos, Stuck> {
        let me = self.cell();
        let near = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z)));
        let mut near: Vec<_> = near.collect();
        near.sort_unstable_by_key(|(x, z)| (x * x + z * z, *x, *z));
        let fits = |origin: BlockPos| {
            pieces.iter().all(|(_, d)| {
                let p = origin.offset(*d);
                let ours = self.mine.contains(&[p.x, p.y, p.z]);
                self.is_solid(p.offset([0, -1, 0])) && !self.wet(p) && !ours && p != me
            })
        };
        let mut spots = near.into_iter().map(|(x, z)| me.offset([x, 0, z]));
        spots
            .find(|&o| fits(o))
            .ok_or_else(|| "附近没有平地搭流体线".to_owned())
    }

    /// 从后往前拆，收回背包。
    fn tear_down(&mut self, origin: BlockPos, pieces: &[Piece]) -> Result<(), Stuck> {
        for (item, d) in pieces.iter().rev() {
            self.uproot(origin.offset(*d), item)?;
        }
        Ok(())
    }

    fn work_line(
        &mut self,
        origin: BlockPos,
        line: &[Stage],
        counts: &[u32],
        w: &Way,
        depth: u32,
    ) -> Result<(), Stuck> {
        let at: Vec<BlockPos> = (0..)
            .step_by(2)
            .take(line.len())
            .map(|x| origin.offset([x, 0, 0]))
            .collect();
        for (stage, &pos) in line.iter().zip(&at) {
            self.power_up(origin, pos, &stage.machine, depth)?;
        }
        let target = *at.last().ok_or("流体线是空的")?;
        let last = line.len() - 1;
        // 先点好成品，再从源头往下投料。
        self.choose(target, w, &line[last].items)?;
        for ((stage, &pos), n) in line.iter().zip(&at).zip(counts) {
            for (k, c) in &stage.items {
                self.load_stage(pos, k, c * n)?;
            }
        }
        let lots = counts[last];
        let product = &line[last].product;
        let want = line[last].out * lots;
        let most = w.secs * f64::from(lots) * PATIENCE + 60.0;
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let mut spent = 0.0;
        let made = loop {
            self.wait(2.0);
            spent += 2.0;
            let out = self.window(target).map_or(0, |window| {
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
                for &pos in &at {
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
        self.collect(target)?;
        for &pos in &at {
            self.collect(pos)?;
            self.unload(pos)?;
        }
        made
    }

    /// 电源调到机器的档，发电机添燃料。
    fn power_up(
        &mut self,
        origin: BlockPos,
        machine: BlockPos,
        key: &str,
        depth: u32,
    ) -> Result<(), Stuck> {
        let column = self.column_placed(origin, machine);
        for p in column {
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

    fn column_placed(&self, origin: BlockPos, machine: BlockPos) -> Vec<BlockPos> {
        (1..=4)
            .map(|z| BlockPos::new(machine.x, origin.y, origin.z + z))
            .collect()
    }

    /// 右键放料，放不进去的走窗口。
    fn load_stage(&mut self, at: BlockPos, key: &str, n: u32) -> Result<(), Stuck> {
        self.face(at)?;
        if self.feed(at, key, n).is_ok() {
            return Ok(());
        }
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

fn is_pump(machine: &str) -> bool {
    machine.starts_with("water_pump")
}
