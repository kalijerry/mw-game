//! 给准星信息看的散热读数：带了多少、带得动多少。

use super::{ConverterBlock, Converters};
use mw_power::inverter::{panels_capacity, Inverter};
use mw_world::BlockPos;

/// 一台变流柜或逆变站的散热读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cooling {
    /// 是逆变站（按光伏板数）；否则是变流柜（按旁边的设备数）。
    pub station: bool,
    /// 现在带的数目。
    pub load: usize,
    /// 散热带得动的数目。
    pub capacity: usize,
}

impl Converters {
    pub(in crate::cables) fn readout(&self, pos: BlockPos) -> Option<Cooling> {
        match self.at.get(&pos)? {
            ConverterBlock::Cabinet(_) => {
                let (load, capacity) = self.cooling(pos);
                Some(Cooling {
                    station: false,
                    load,
                    capacity,
                })
            }
            ConverterBlock::Inverter(Inverter::Central) => Some(Cooling {
                station: true,
                load: self.served.get(&pos).copied().unwrap_or(0),
                capacity: panels_capacity(self.heat_at(pos)),
            }),
            _ => None,
        }
    }

    /// 网里有没有逆变站：有就不能只改一节电缆的接线。
    pub(in crate::cables) fn has_station(&self) -> bool {
        !self.served.is_empty()
    }
}
