//! 整座厂：照厂房图纸把外壳和设备建起来。
//!
//! 走玩家的入口：摆终端、工程仓和箱子，把料放进去，在终端上照图纸开工，由飞行机搭。
//! 建厂的料从空手攒不出来（要几千格洁净板和整机），所以走成品开局发下来，报告里写明。
//! 地形不在这一步里管，用超平坦世界。

use crate::bot::{Bot, Stuck};
use mw_play::{HallPrint, HALL_PRINTS};
use mw_world::BlockPos;
mod aluminum;
mod forge;
mod hammer;
mod light_omni;
mod light_real;
mod outside;
mod particle;
mod power_station;
mod reactor;
mod report;
mod rubber;
mod steam;
mod steel;
mod supply;
mod survey;
mod tungsten;

/// 一次开工最多等多久，游戏秒。
const RAISE_LIMIT: f32 = 2400.0;
/// 这么久一格没动就当开工被拒。
const STALL_LIMIT: f32 = 120.0;

pub use report::{to_json, Outcome};

/// 建起来的一座厂房。
pub struct Hall {
    /// 照的图纸。
    pub print: &'static HallPrint,
    /// 终端位置。
    pub terminal: BlockPos,
}

impl Hall {
    /// 图纸上的一格在世界里的位置（不转向）。
    pub fn at(&self, cell: [i32; 3]) -> BlockPos {
        let from = [0, 1, 2].map(|i| cell[i] - self.print.terminal[i]);
        self.terminal.offset(from)
    }
}

/// 按稳定键找图纸。
pub fn print_of(id: &str) -> Result<&'static HallPrint, Stuck> {
    let found = HALL_PRINTS.iter().find(|p| p.id == id);
    found.copied().ok_or_else(|| format!("没有厂房图纸 {id}"))
}

impl Bot {
    /// 找好水脉，在面前照图纸 `id` 建一座厂房：备料、摆终端和工程仓、开工，等飞行机搭完。
    pub fn raise_hall(&mut self, id: &str, seed: i64) -> Result<Hall, Stuck> {
        let print = print_of(id)?;
        // 终端开在站位的 [2, 0, 8] 处，水泵相对终端的位置由图纸定。
        let wells: Vec<[i32; 2]> = outside::pumps(print.id)
            .map(|c| [c[0] - print.terminal[0] + 2, c[2] - print.terminal[2] + 8])
            .collect();
        self.go_to_wells(&wells, seed)?;
        let terminal = self.cell().offset([2, 0, 8]);
        let hall = Hall { print, terminal };
        self.stock_depot(&hall)?;
        self.give(print.terminal_block, 1)?;
        self.place_firmly(print.terminal_block, terminal)?;
        // 站到图纸外面，免得占着要放方块的格子。
        self.reach_to_place(terminal.offset([0, 0, -3]))?;
        self.wait(2.0);
        let gaps = |bot: &Bot| {
            let plan = bot.game.hall_plan(terminal, id, 0);
            plan.map(|p| (p.gaps().count(), p.blocked))
        };
        let (all, blocked) = gaps(self).ok_or("终端用不了这张图纸")?;
        if blocked > 0 {
            return Err(format!("场地有 {blocked} 格挡着"));
        }
        if !self.game.request_hall(terminal, id, 0) {
            return Err("开工命令发不出去".into());
        }
        let (mut left, mut spent, mut still) = (all, 0.0, 0.0);
        while left > 0 {
            self.wait(10.0);
            spent += 10.0;
            let now = gaps(self).ok_or("终端不见了")?.0;
            still = if now < left { 0.0 } else { still + 10.0 };
            left = now;
            if self.diary.loud {
                eprintln!("    施工 {}/{all}（{spent:.0} 秒）", all - left);
            }
            if still >= STALL_LIMIT || spent >= RAISE_LIMIT {
                return Err(format!("施工停在还差 {left}/{all} 格"));
            }
        }
        Ok(hall)
    }
}

impl Bot {
    /// 把创造电源从默认的四档调到 `tier` 档：和玩家右键一样，一下升一档。
    pub(super) fn set_source_tier(&mut self, at: BlockPos, tier: u8) -> Result<(), Stuck> {
        self.face(at)?;
        for _ in 4..tier {
            self.use_block(at)?;
        }
        Ok(())
    }
}
