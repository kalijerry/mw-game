//! 催化熔炉出星熔合金：搭小型结构，接电，酿催化液送进去，投料，取锭。
//!
//! 结构照 `mw-structure` 的小型催化熔炉蓝图；格子相对控制器脚下那根电缆。
//! 设备和料走成品开局直接发，报告里写明。

use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

/// 水泵相对原点的格子。
const PUMP: [i32; 3] = [-7, 1, 1];
/// 依次摆下的东西，后摆的靠着先摆的。
const PARTS: &[([i32; 3], &str)] = &[
    // 悬在地面上一格的件先垫上石头，免得只能靠着机器的面去摆。
    ([0, 0, 1], "stone"),
    ([0, 0, -1], "stone"),
    ([-1, 0, 1], "stone"),
    ([-2, 0, 1], "stone"),
    ([-3, 0, 1], "stone"),
    ([-4, 0, 1], "stone"),
    ([-5, 0, 1], "stone"),
    ([-6, 0, 1], "stone"),
    ([-7, 0, 1], "stone"),
    ([-3, 0, 2], "stone"),
    ([-3, 0, 3], "stone"),
    ([-7, 0, 2], "stone"),
    ([-8, 0, 2], "stone"),
    ([-7, 0, 3], "stone"),
    // 一圈矮台阶：踩上去视线才高过两格，能从上面摆。
    ([-2, 0, 3], "stone"),
    ([-1, 0, 3], "stone"),
    ([0, 0, 3], "stone"),
    ([1, 0, 3], "stone"),
    ([2, 0, 3], "stone"),
    ([-2, 0, -2], "stone"),
    ([-1, 0, -2], "stone"),
    ([0, 0, -2], "stone"),
    ([1, 0, -2], "stone"),
    ([2, 0, -2], "stone"),
    ([1, 0, 2], "stone"),
    ([2, 0, 1], "stone"),
    ([2, 0, -1], "stone"),
    // 能量口下面接电缆和电源。
    ([0, 0, 0], "cable_t7"),
    ([1, 0, 0], "cable_t7"),
    ([2, 0, 0], "creative_source"),
    // 四周的立柱给物品口和外壳垫脚。
    ([-1, 0, 0], "stone"),
    ([-1, 1, 0], "stone"),
    ([1, 1, 0], "stone"),
    ([-1, 0, -1], "stone"),
    ([-1, 1, -1], "stone"),
    ([1, 0, -1], "stone"),
    ([1, 1, -1], "stone"),
    ([1, 0, 1], "stone"),
    ([1, 1, 1], "stone"),
    ([0, 1, 0], "catalyst_forge_energy_port_t7"),
    ([0, 1, 1], "catalyst_forge_catalyst_in"),
    ([0, 1, -1], "catalyst_forge_residue_out"),
    ([1, 2, -1], "catalyst_forge_shell"),
    ([-1, 2, -1], "catalyst_forge_shell"),
    ([0, 2, -1], "catalyst_forge_shell"),
    ([-1, 1, 1], "fluid_pipe"),
    ([0, 2, 0], "catalyst_forge_controller"),
    ([-1, 2, 0], "catalyst_forge_item_in"),
    ([1, 2, 0], "catalyst_forge_item_out"),
    ([1, 2, 1], "catalyst_forge_shell"),
    ([-1, 2, 1], "catalyst_forge_shell"),
    ([0, 3, -1], "stone"),
    ([0, 3, 0], "catalyst_forge_coil_t7"),
    // 西边一行：水泵、管、酿造器、管，接催化液入口。管子从坐标小的一端流向大的一端。
    ([-2, 1, 1], "fluid_pipe"),
    ([-3, 1, 1], "catalyst_brewer"),
    ([-4, 1, 1], "fluid_pipe"),
    ([-5, 1, 1], "fluid_pipe"),
    ([-6, 1, 1], "fluid_pipe"),
    (PUMP, "water_pump_t1"),
    ([-3, 1, 2], "cable_t5"),
    ([-3, 1, 3], "creative_source"),
    ([-7, 1, 2], "cable_t1"),
    ([-8, 1, 2], "generator"),
    ([-7, 1, 3], "generator"),
];
/// 一炉的料。
const INPUTS: [(&str, u32); 5] = [
    ("catalyst_alloy_ingot", 4),
    ("dense_core_iron", 1),
    ("dense_core_copper", 1),
    ("dense_core_nickel", 1),
    ("ingot_platinum", 2),
];
/// 成品和一炉出几件。
const PRODUCT: (&str, u32) = ("stellar_alloy_ingot", 2);
/// 最多等多久，游戏秒。
const LIMIT: f32 = 480.0;
/// 摆件后退到原点南边几格。
const STANDOFF: i32 = 6;
/// 原点相对开工时站位。
const ORIGIN: [i32; 3] = [4, 0, 6];

impl Bot {
    /// 搭催化熔炉炼一炉星熔合金，返回拿到的件数。
    pub fn run_forge(&mut self, seed: i64) -> Result<u32, Stuck> {
        let pump = [ORIGIN[0] + PUMP[0], ORIGIN[2] + PUMP[2]];
        self.go_to_wells(&[pump], seed)?;
        let origin = self.cell().offset(ORIGIN);
        for &(cell, item) in PARTS {
            self.give(item, 3)?;
            // 摆完一件就退到南边空地，免得爬到结构上下不来。
            self.place_firmly(item, origin.offset(cell))?;
            // 电源趁还没被结构挡住就调档：西头那台带酿造器（五档），东头那台带熔炉（七档）。
            if item == "creative_source" {
                let tier = if cell[0] < 0 { 5 } else { 7 };
                self.set_source_tier(origin.offset(cell), tier)?;
            }
            self.stand_at(origin.offset([cell[0], 0, STANDOFF]))?;
        }
        for &(cell, item) in PARTS {
            if item == "generator" {
                self.fuel_up(origin.offset(cell))?;
            }
        }
        let brewer = origin.offset([-3, 1, 1]);
        self.put_in(brewer, "catalyst_precursor_t7", 4)?;
        let item_in = origin.offset([-1, 2, 0]);
        for (item, n) in INPUTS {
            self.put_in(item_in, item, n)?;
        }
        let out = origin.offset([1, 2, 0]);
        self.face(out)?;
        let (item, want) = PRODUCT;
        let mut spent = 0.0;
        loop {
            let window = self.window(out).ok_or("出料口打不开")?;
            let made = window.outputs.iter().filter(|(k, _)| k == item);
            if made.map(|(_, n)| *n).sum::<u32>() >= want {
                self.collect(out)?;
                return Ok(self.have(item));
            }
            if spent >= LIMIT {
                let why = self.forge_state(origin);
                return Err(format!("催化熔炉等了 {spent:.0} 秒没出锭。{why}"));
            }
            self.wait(15.0);
            spent += 15.0;
        }
    }

    fn stand_at(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let here = self.cell();
        let way = glam::Vec3::new((at.x - here.x) as f32, 0.0, (at.z - here.z) as f32);
        self.go(self.feet() + way, &|_, c| (c.x, c.z) == (at.x, at.z))
    }

    fn put_in(&mut self, at: BlockPos, item: &str, n: u32) -> Result<(), Stuck> {
        self.give(item, n)?;
        self.face(at)?;
        self.insert(at, item, n)
    }

    /// 各个口和机器里现在有什么，给报告用。
    fn forge_state(&mut self, origin: BlockPos) -> String {
        let mut out = String::new();
        for &(cell, name) in PARTS {
            let at = origin.offset(cell);
            let plain = ["cable", "fluid_pipe", "creative", "shell", "coil", "stone"];
            if plain.iter().any(|p| name.contains(p)) || self.face(at).is_err() {
                continue;
            }
            let Some(w) = self.window(at) else {
                out += &format!("{name} 没有窗口；");
                continue;
            };
            let tanks: Vec<_> = w.tanks.iter().map(|t| (&t.fluid, t.amount)).collect();
            let status = self.game.window_status(&w, &self.items);
            out += &format!(
                "{name} 进{:?} 出{:?} 罐{tanks:?} {status}；",
                w.inputs, w.outputs
            );
        }
        out
    }
}
