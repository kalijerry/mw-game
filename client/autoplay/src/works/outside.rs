//! 厂房墙外的事：接电、造流体、投料、从出料口取成品。
//!
//! 每座厂一份 [`Spec`]，格子坐标和图纸一致（不转向），墙外的格子可以是负数或超出图纸。
//! 流体靠几台小机器现做现送；管道默认从坐标小的一端流向大的一端，所以供液的机器都摆在西头。

use super::Hall;
use crate::bot::{Bot, Stuck};
use mw_play::sorter_api::cover::{cover_item, CoverWant};

/// 一座厂房墙外怎么接。
pub(super) struct Spec {
    print: &'static str,
    /// 墙外依次摆下的东西。
    parts: &'static [([i32; 3], &'static str)],
    /// 哪台机器的哪一面贴泵件、抽第几个输出罐（从 1 起）；面序号 0 至 5 是 ±x、±y、±z。
    pumps_on: &'static [([i32; 3], u8, u8)],
    /// 往哪个进料口投什么、投多少。
    feeds: &'static [([i32; 3], &'static str, u32)],
    /// 出料口、成品、要几件。
    product: ([i32; 3], &'static str, u32),
}

/// 图纸 `id` 的水泵要摆在哪几格。
pub(super) fn pumps(id: &str) -> impl Iterator<Item = [i32; 3]> + '_ {
    let spec = SPECS.iter().filter(move |s| s.print == id);
    let parts = spec.flat_map(|s| s.parts);
    parts
        .filter(|(_, n)| n.starts_with("water_pump"))
        .map(|&(c, _)| c)
}

/// 会接的厂房。
const SPECS: [Spec; 1] = [Spec {
    print: "chip_shop",
    parts: &[
        // 蒸馏水：水泵、蒸馏釜，接 4 号位的进液口。
        ([-5, 1, 4], "water_pump_t1"),
        ([-4, 1, 4], "fluid_pipe"),
        ([-3, 1, 4], "still_t1"),
        ([-2, 1, 4], "fluid_pipe"),
        ([-1, 1, 4], "fluid_pipe"),
        // 氢和氧：水泵、电解机。氢走默认的第一个输出罐；氧从南面贴泵件抽第二个。
        ([-5, 1, 6], "water_pump_t1"),
        ([-4, 1, 6], "fluid_pipe"),
        ([-3, 1, 6], "electrolyzer_t1"),
        ([-2, 1, 6], "fluid_pipe"),
        ([-1, 1, 6], "fluid_pipe"),
        ([-3, 1, 7], "fluid_pipe"),
        ([-3, 1, 8], "fluid_pipe"),
        ([-2, 1, 8], "fluid_pipe"),
        ([-1, 1, 8], "fluid_pipe"),
        // 两行之间走一条一档电缆，发电机都在西头：贴着管子的发电机会让管子多出一个端点。
        ([-3, 1, 5], "cable_t1"),
        ([-4, 1, 5], "cable_t1"),
        ([-5, 1, 5], "cable_t1"),
        ([-6, 1, 5], "cable_t1"),
        ([-7, 1, 5], "cable_t1"),
        ([-8, 1, 5], "cable_t1"),
        ([-6, 1, 4], "generator"),
        ([-6, 1, 6], "generator"),
        ([-7, 1, 4], "generator"),
        ([-7, 1, 6], "generator"),
        ([-8, 1, 4], "generator"),
        ([-8, 1, 6], "generator"),
        // 东头三个能量口各接一台。
        ([41, 1, 2], "cable_t5"),
        ([42, 1, 2], "creative_source"),
        ([41, 1, 4], "cable_t5"),
        ([42, 1, 4], "creative_source"),
        ([41, 1, 6], "cable_t5"),
        ([42, 1, 6], "creative_source"),
    ],
    pumps_on: &[([-3, 1, 6], 4, 2)],
    feeds: &[
        ([0, 1, 2], "polysilicon", 64),
        ([0, 1, 12], "quartz_crucible", 32),
        ([0, 1, 14], "mask_blank", 4),
    ],
    product: ([40, 1, 9], "chip_g2", 8),
}];

/// 投产最多等多久出够成品，游戏秒。
const RUN_LIMIT: f32 = 480.0;

impl Bot {
    /// 给建好的厂房接电、供液、投料，等出料口出够成品，返回件数。
    pub fn run_hall(&mut self, hall: &Hall) -> Result<u32, Stuck> {
        let id = hall.print.id;
        let spec = SPECS.iter().find(|s| s.print == id);
        let spec = spec.ok_or_else(|| format!("还不会给 {id} 接线"))?;
        self.built = Some([hall.at([0, 0, 0]), hall.at(hall.print.last)]);
        for &(cell, item) in spec.parts {
            self.give(item, 1)?;
            self.place_firmly(item, hall.at(cell))?;
        }
        // 泵件要在发电前贴好，不然第二根管子会先抽到氢。
        for &(cell, face, outlet) in spec.pumps_on {
            let at = hall.at(cell);
            let want = CoverWant::PumpAt {
                pull: false,
                tier: 0,
                outlet,
            };
            self.give("cover_pump_t0", 1)?;
            self.face(at)?;
            self.configure(at, &cover_item(face, Some(&want)))?;
        }
        for &(cell, item) in spec.parts {
            // 厂房能量口是五档。
            if item == "creative_source" {
                self.set_source_tier(hall.at(cell), 5)?;
            }
            if item == "generator" {
                self.fuel_up(hall.at(cell))?;
            }
        }
        for &(cell, item, n) in spec.feeds {
            self.give(item, n)?;
            let port = hall.at(cell);
            self.face(port)?;
            self.insert(port, item, n)?;
        }
        let (cell, item, want) = spec.product;
        let port = hall.at(cell);
        self.face(port)?;
        let mut spent = 0.0;
        loop {
            let window = self.window(port).ok_or("出料口打不开")?;
            let made = window.outputs.iter().filter(|(k, _)| k == item);
            let made: u32 = made.map(|(_, n)| *n).sum();
            if made >= want {
                self.collect(port)?;
                return Ok(self.have(item));
            }
            if spent >= RUN_LIMIT {
                let why = self.hall_state(hall, spec);
                return Err(format!(
                    "{id} 等了 {spent:.0} 秒只出 {made} 件 {item}。{why}"
                ));
            }
            if self.diary.loud && (spent as u32).is_multiple_of(120) {
                eprintln!("    投产 {spent:.0} 秒：{}", self.hall_state(hall, spec));
            }
            self.wait(15.0);
            spent += 15.0;
            if (spent as u32).is_multiple_of(150) {
                for &(cell, item) in spec.parts {
                    if item == "generator" {
                        self.fuel_up(hall.at(cell))?;
                    }
                }
            }
        }
    }

    /// 给一台发电机添煤。
    pub(super) fn fuel_up(&mut self, at: mw_world::BlockPos) -> Result<(), Stuck> {
        self.give("coal", 24)?;
        self.face(at)?;
        self.refuel(at, 0)
    }

    /// 各个口和墙外机器里现在有什么，给报告用。
    fn hall_state(&mut self, hall: &Hall, spec: &Spec) -> String {
        let ports = hall.print.layout().into_iter();
        let ports = ports.filter(|(_, n)| n.starts_with("port_"));
        let ports = ports.map(|(cell, n)| (cell, n.to_owned()));
        let small = spec.parts.iter().filter(|(_, n)| {
            !n.starts_with("fluid_pipe") && !n.starts_with("cable") && !n.starts_with("creative")
        });
        let all: Vec<_> = ports
            .chain(small.map(|&(c, n)| (c, n.to_owned())))
            .collect();
        let mut out = String::new();
        for (cell, name) in all {
            let at = hall.at(cell);
            if name.starts_with("port_energy") || self.face(at).is_err() {
                continue;
            }
            let Some(w) = self.window(at) else {
                out += &format!("{name}{cell:?} 没有窗口；");
                continue;
            };
            let tanks: Vec<_> = w
                .tanks
                .iter()
                .map(|t| (t.fluid.clone(), t.amount))
                .collect();
            out += &format!(
                "{name}{cell:?} 进{:?} 出{:?} 罐{tanks:?} {}；",
                w.inputs,
                w.outputs,
                self.game.window_status(&w, &self.items)
            );
        }
        out
    }
}
