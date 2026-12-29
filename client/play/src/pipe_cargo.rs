//! 管里在途货的画面数据：单机读本机工厂线，联机读服务端回给客户端的位置。
//!
//! 只给纯整数位置和按物品名定的颜色，画成什么样由桌面客户端决定。

use crate::game::VoxelGame;
pub use mw_factory_host::{
    item_color, CargoMark as PipeCargo, CartMark, FaceMark, FluidMark as PipeFlow, GateToolMark,
    Loco, RocketMark, ShipMark, TetherMark, TrainMark, Wagon, WireMark, WorkshopMarks,
};
pub use mw_machine::{FaceMode, FACE_STEPS};
use mw_player::cell_at;
use mw_world::Coord;

/// 单机只画这么远（格）以内的搬运车，与服务端回给联机玩家的范围相同。
const CART_RADIUS: i32 = 48;
/// 单机只画水平这么远（格）以内的货船，与服务端相同。
const SHIP_RADIUS: i32 = 320;

impl VoxelGame {
    /// 现在管里所有在途货。联机时是最近一次服务端回来的位置；没有工厂线时为空。
    pub fn pipe_cargo(&mut self) -> Vec<PipeCargo> {
        let ms = self.since_marks();
        let Some(life) = &self.remote_life else {
            return Vec::new();
        };
        life.marks.cargo.iter().map(|m| advance(*m, ms)).collect()
    }

    /// 现在有液体的流体管格。单机读本机工厂，联机是最近一次服务端回来的。总开关关着时为空。
    pub fn pipe_flows(&self) -> Vec<PipeFlow> {
        if !self.visible_production() {
            return Vec::new();
        }
        match (
            &self.remote_life,
            self.dim.simulation.state().factory.as_ref(),
        ) {
            (Some(life), _) => life.marks.fluids.clone(),
            (None, Some(factory)) => factory.fluid_marks(),
            (None, None) => Vec::new(),
        }
    }

    /// 画液流动画用的毫秒数。
    pub fn flow_clock_ms(&mut self) -> u64 {
        self.picture_ms()
    }

    /// 附近厂房里的搬运车。单机读本机工厂，联机是最近一次服务端回来的。
    pub fn carts(&self) -> Vec<CartMark> {
        let ms = self.since_marks();
        let carts = match (
            &self.remote_life,
            self.dim.simulation.state().factory.as_ref(),
        ) {
            (Some(life), _) => life.marks.carts.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.cart_marks(at.to_array(), CART_RADIUS)
            }
            (None, None) => Vec::new(),
        };
        carts.into_iter().map(|m| m.after(ms)).collect()
    }

    /// 附近航线上的货船。单机读本机工厂，联机是最近一次服务端回来的。
    pub fn ships(&self) -> Vec<ShipMark> {
        let ms = self.since_marks();
        let ships = match (
            &self.remote_life,
            self.dim.simulation.state().factory.as_ref(),
        ) {
            (Some(life), _) => life.marks.ships.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.ship_marks(at.to_array(), SHIP_RADIUS)
            }
            (None, None) => Vec::new(),
        };
        ships.into_iter().map(|m| m.after(ms)).collect()
    }

    /// 附近铁路上的列车。单机读本机工厂，联机按最近一次服务端回来的位置和车速往前推。
    pub fn trains(&self) -> Vec<TrainMark> {
        let ms = u64::from(self.since_marks());
        let trains = match (
            &self.remote_life,
            self.dim.simulation.state().factory.as_ref(),
        ) {
            (Some(life), _) => life.marks.trains.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.train_marks(at.to_array(), SHIP_RADIUS)
            }
            (None, None) => Vec::new(),
        };
        trains.into_iter().map(|m| m.after(ms)).collect()
    }

    /// 附近发射场上的火箭和转运车。单机读本机工厂，联机是最近一次服务端回来的。
    pub fn rockets(&self) -> Vec<RocketMark> {
        let ms = self.since_marks();
        let factory = self.dim.simulation.state().factory.as_ref();
        let marks = match (&self.remote_life, factory) {
            (Some(life), _) => life.marks.rockets.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.rocket_marks(at.to_array(), SHIP_RADIUS)
            }
            (None, None) => Vec::new(),
        };
        marks.into_iter().map(|m| m.after(ms)).collect()
    }

    /// 附近跃迁门工地轨道上离位开动的吊机与冷源车。总开关关着时为空。
    pub fn gate_tools(&self) -> Vec<GateToolMark> {
        if !self.visible_production() {
            return Vec::new();
        }
        let ms = self.since_marks();
        let factory = self.dim.simulation.state().factory.as_ref();
        let marks = match (&self.remote_life, factory) {
            (Some(life), _) => life.marks.gate_tools.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.gate_tool_marks(at.to_array(), SHIP_RADIUS)
            }
            (None, None) => Vec::new(),
        };
        marks.into_iter().map(|m| m.after(ms)).collect()
    }

    /// 附近的缆绳和爬升器。单机读本机工厂，联机是最近一次服务端回来的。
    pub fn tethers(&self) -> Vec<TetherMark> {
        let ms = self.since_marks();
        let factory = self.dim.simulation.state().factory.as_ref();
        let marks = match (&self.remote_life, factory) {
            (Some(life), _) => life.marks.tethers.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.tether_marks(at.to_array(), SHIP_RADIUS)
            }
            (None, None) => Vec::new(),
        };
        marks.into_iter().map(|m| m.after(ms)).collect()
    }

    /// 附近架空线路的导线。单机读本机工厂，联机是最近一次服务端回来的。
    pub fn wires(&self) -> Vec<WireMark> {
        let factory = self.dim.simulation.state().factory.as_ref();
        match (&self.remote_life, factory) {
            (Some(life), _) => life.marks.wires.clone(),
            (None, Some(factory)) => {
                let at = cell_at(self.player().body.pos);
                factory.wire_marks(at.to_array(), SHIP_RADIUS)
            }
            (None, None) => Vec::new(),
        }
    }

    /// 联机：存下服务端回来的在途货、机器进出面和搬运车，下一帧画出来。
    pub fn set_remote_marks(&mut self, marks: WorkshopMarks) {
        if let Some(life) = &mut self.remote_life {
            // 断面不随区块下发：上一份有、这一份没有的接回来。
            let world = self.dim.streamer.world_mut();
            let at = |c: [Coord; 3]| mw_world::BlockPos::new(c[0], c[1], c[2]);
            for &(cell, _) in &life.marks.cuts {
                if !marks.cuts.iter().any(|&(c, _)| c == cell) {
                    world.set_cut(at(cell), 0);
                }
            }
            for &(cell, mask) in &marks.cuts {
                world.set_cut(at(cell), mask);
            }
            life.marks = marks;
            life.marks_at = Some(std::time::Instant::now());
        }
    }

    /// 附近改过进出面的机器：单机读本机工厂线，联机用服务端回的。
    pub fn face_marks(&mut self) -> Vec<FaceMark> {
        match &self.remote_life {
            Some(life) => life.marks.faces.clone(),
            None => Vec::new(),
        }
    }
}

/// 收到之后又过了 `ms` 毫秒：按速度往前走，最多走到这一格的出口，下一份回复来了再换格。
fn advance(mut m: PipeCargo, ms: u32) -> PipeCargo {
    m.permille = (m.permille + m.rate.saturating_mul(ms) / 1000).min(1000);
    m
}

impl VoxelGame {
    fn since_marks(&self) -> u32 {
        match &self.remote_life {
            // 出图工具拍短片：每帧之间隔着很久的渲染时间，不按墙钟往前推。
            Some(_) if self.picture_clock_held() => 0,
            Some(life) => {
                let at = life.marks_at;
                at.map_or(0, |t| t.elapsed().as_millis().min(500) as u32)
            }
            None => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_keeps_moving_between_replies_but_stays_in_its_cell() {
        let m = PipeCargo {
            cell: [0; 3],
            from: None,
            to: None,
            permille: 900,
            rate: 1000,
            count: 4,
            color: 0,
        };
        assert_eq!(advance(m, 0).permille, 900);
        assert_eq!(advance(m, 50).permille, 950);
        assert_eq!(advance(m, 400).permille, 1000, "不越过格子出口");
    }
}
