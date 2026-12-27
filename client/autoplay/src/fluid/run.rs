//! 在世界里摆线、投料、等成品、拆线。
//!
//! 版面（俯视）：主线的机器在 z=0 上每隔一格一台，中间是流体管；管里默认从坐标小的一端
//! 流向大的一端，所以源头在西头。第二种流体的支线在 z=-2，从北面接进出成品的那台。
//! 每台机器单独接一列电（主线往南，支线往北），列和列不挨着，各档机器互不过压。

use super::{Plan, Stage};
use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::Way;
use crate::power::{cable_for_tier, station_tier, wire_line_for};
use mw_play::sorter_api::cover::{cover_item, CoverWant};
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 找空地时离脚下最远几格。
const REACH: i32 = 8;
/// 按估计时间的几倍等成品。
const PATIENCE: f64 = 6.0;
/// 支线从北面进末级机器：贴泵件的面号，和这条线要进的第二个进料罐。
const NORTH_FACE: u8 = 5;
const SECOND_TANK: u8 = 2;
const INLET_COVER: &str = "cover_pump_t0";
/// 作弊开局才有的电源。
const FREE_SOURCE: &str = "creative_source";

/// 要摆的一件：物品键和相对主线西头机器的位置。
type Piece = (String, [i32; 3]);

/// 线上的一台机器：在哪，电往哪边接。
struct Node<'a> {
    stage: &'a Stage,
    at: [i32; 3],
    south: i32,
}

impl Bot {
    /// 每台机器身后那一列电，从贴着机器的那格往外数。
    fn column(&self, machine: &str) -> Vec<&'static str> {
        if self.free(FREE_SOURCE) > 0 {
            return vec![cable_for_tier(station_tier(machine)), FREE_SOURCE];
        }
        wire_line_for(machine)
    }

    /// 出成品那台的横坐标决定支线摆在哪：支线末级正对着它。
    fn nodes<'a>(plan: &'a Plan) -> Vec<Node<'a>> {
        let end = 2 * (plan.main.len() as i32 - 1);
        let main = (0..).zip(&plan.main).map(|(i, stage)| Node {
            stage,
            at: [2 * i, 0, 0],
            south: 1,
        });
        let first = end - 2 * (plan.side.len() as i32 - 1);
        let side = (0..).zip(&plan.side).map(|(i, stage)| Node {
            stage,
            at: [first + 2 * i, 0, -2],
            south: -1,
        });
        // 支线在前：源头先投料。
        side.chain(main).collect()
    }

    fn pieces(&self, plan: &Plan) -> Vec<Piece> {
        let pipe = |at| ("fluid_pipe".to_owned(), at);
        let end = 2 * (plan.main.len() as i32 - 1);
        let mut out = Vec::new();
        for (i, node) in Self::nodes(plan).iter().enumerate() {
            let [x, y, z] = node.at;
            // 每条线头一台以外，西边都有一节管子。
            let head = i == 0 || (i == plan.side.len() && z == 0);
            if !head {
                out.push(pipe([x - 1, y, z]));
            }
            out.push((node.stage.machine.clone(), node.at));
            for (step, key) in (1..).zip(self.column(&node.stage.machine)) {
                out.push((key.to_owned(), [x, y, z + node.south * step]));
            }
        }
        if !plan.side.is_empty() {
            out.push(pipe([end, 0, -1]));
        }
        out
    }

    pub(super) fn lay_and_run(
        &mut self,
        plan: &Plan,
        counts: (&[u32], &[u32]),
        w: &Way,
        depth: u32,
    ) -> Result<(), Stuck> {
        let pieces = self.pieces(plan);
        let mut need: BTreeMap<&str, u32> = BTreeMap::new();
        for (k, _) in &pieces {
            *need.entry(k.as_str()).or_default() += 1;
        }
        if !plan.side.is_empty() {
            *need.entry(INLET_COVER).or_default() += 1;
        }
        let need: Vec<(String, u32)> = need.into_iter().map(|(k, n)| (k.to_owned(), n)).collect();
        self.supply(&need, 1, depth)?;
        let laid = self.lay(&pieces, !plan.side.is_empty());
        for (k, n) in &need {
            self.release(k, *n);
        }
        let origin = laid?;
        let made = self.work_line(origin, plan, counts, w, depth);
        let cleared = self.tear_down(origin, &pieces);
        made.and(cleared)
    }

    /// 找地方把整条线摆下，返回西头机器的位置和摆了几件。
    /// `linked`：最后一件是接支线的管，摆它之前先给末级机器指定第二个进料罐。
    fn lay(&mut self, pieces: &[Piece], linked: bool) -> Result<BlockPos, Stuck> {
        let wells: Vec<[i32; 2]> = pieces
            .iter()
            .filter(|p| is_pump(&p.0))
            .map(|p| [p.1[0] + 2, p.1[2] + 4])
            .collect();
        let origin = if wells.is_empty() {
            self.flat_spot(pieces)?
        } else {
            // 水泵要装在地下水脉上：走过去，就在身边开线。
            self.go_to_wells(&wells, self.seed)?;
            self.cell().offset([2, 0, 4])
        };
        let cells: Vec<BlockPos> = pieces.iter().map(|p| origin.offset(p.1)).collect();
        self.level(&cells)?;
        for (i, (item, d)) in pieces.iter().enumerate() {
            let at = origin.offset(*d);
            let put = if linked && i + 1 == pieces.len() {
                let target = at.offset([0, 0, 1]);
                self.second_inlet(target)
                    .and_then(|()| self.place_firmly(item, at))
            } else {
                self.place_firmly(item, at)
            };
            if let Err(e) = put {
                self.tear_down(origin, &pieces[..i])?;
                return Err(format!("搭流体线摆 {item}：{e}"));
            }
        }
        Ok(origin)
    }

    /// 流体管默认只进第一个进料罐：在接管面贴抽入泵，把这根管指到第二个。
    fn second_inlet(&mut self, target: BlockPos) -> Result<(), Stuck> {
        let want = CoverWant::PumpAt {
            pull: true,
            tier: 0,
            outlet: SECOND_TANK,
        };
        self.face(target)?;
        self.configure(target, &cover_item(NORTH_FACE, Some(&want)))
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
        plan: &Plan,
        (counts, side): (&[u32], &[u32]),
        w: &Way,
        depth: u32,
    ) -> Result<(), Stuck> {
        let nodes = Self::nodes(plan);
        let at: Vec<BlockPos> = nodes.iter().map(|n| origin.offset(n.at)).collect();
        for (node, &pos) in nodes.iter().zip(&at) {
            self.power_up(pos, node.south, &node.stage.machine, depth)?;
        }
        let line: Vec<&Stage> = nodes.iter().map(|n| n.stage).collect();
        let counts: Vec<u32> = side.iter().chain(counts).copied().collect();
        let target = *at.last().ok_or("流体线是空的")?;
        let last = line.len() - 1;
        // 先点好成品，再从源头往下投料。
        self.choose(target, w, &line[last].items)?;
        for ((stage, &pos), n) in line.iter().zip(&at).zip(&counts) {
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
        machine: BlockPos,
        south: i32,
        key: &str,
        depth: u32,
    ) -> Result<(), Stuck> {
        for step in 1..=4 {
            let p = machine.offset([0, 0, south * step]);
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
