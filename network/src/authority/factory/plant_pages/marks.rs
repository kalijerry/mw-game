//! 供联机场景同步的只读运输标记。

use super::FactoryHost;
use mw_coord::Coord;
use mw_factory_host::{CartMark, GateToolMark, RocketMark, ShipMark, TetherMark, TrainMark};

impl FactoryHost {
    /// `center` 各轴 `radius` 格以内的搬运车。
    pub(in crate::authority) fn cart_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<CartMark> {
        self.state.cart_marks(center, radius)
    }

    /// `center` 水平 `radius` 格以内的货船。
    pub(in crate::authority) fn ship_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<ShipMark> {
        self.state.ship_marks(center, radius)
    }

    /// `center` 水平 `radius` 格以内的列车。
    pub(in crate::authority) fn train_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<TrainMark> {
        self.state.train_marks(center, radius)
    }

    /// 发射台在 `center` 水平 `radius` 格以内的火箭和转运车。
    pub(in crate::authority) fn rocket_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<RocketMark> {
        self.state.rocket_marks(center, radius)
    }

    /// 门核心在 `center` 各轴 `radius` 格以内的离位轨道工装。
    pub(in crate::authority) fn gate_tool_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<GateToolMark> {
        self.state.gate_tool_marks(center, radius)
    }

    /// `center` 附近的缆绳和爬升器。
    pub(in crate::authority) fn tether_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<TetherMark> {
        self.state.tether_marks(center, radius)
    }

    pub(in crate::authority) fn wire_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<mw_factory_host::WireMark> {
        self.state.wire_marks(center, radius)
    }
}
