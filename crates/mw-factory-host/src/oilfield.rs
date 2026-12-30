//! 油田的宿主接线：读取井位勘测结果、跟踪集输设备增删、报告集输状态。
//!
//! 集输与储层规则来自 `mw-fluidfield`。

use crate::{Industry, UseHandler};
use mw_fluidfield::gathering::{self, Station};
use mw_fluidfield::reservoir::Reservoir;
use mw_fluidfield::{Field, FieldMap};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, WorldEvent};
use mw_worldgen::LatticeFields;

pub use mw_fluidfield::reservoir::{Bit as WellBit, Mud as WellMud};

const BLOCKS: [(&str, Station); 3] = [
    ("base:oil_gathering_station", Station::Gathering),
    ("base:oil_pump_station", Station::Pump),
    ("base:water_injection_station", Station::Injection),
];

/// 运行中但油井减产的原因码；`reason_item` 带逗号分隔的原因标识。
pub const OIL_SHORT: u8 = 60;

/// 按世界种子查询目标列的地下流体田。空田返回 `None`。
pub fn survey_field(seed: i64, x: Coord, z: Coord) -> Option<Field> {
    LatticeFields::new(seed).field_at(x, z)
}

/// 勘测目标列的原油储层，无原油时返回 `None`。
pub fn survey_oil(seed: i64, x: Coord, z: Coord) -> Option<Reservoir> {
    survey_field(seed, x, z)
        .filter(|field| field.fluid == "crude_oil")
        .map(|field| Reservoir::of(&field))
}

impl crate::FactoryState {
    /// 按版本规则关掉油田集输减产。
    pub fn set_free_gathering(&mut self, free: bool) {
        if let Some(wells) = &self.industry.wells {
            wells.set_free_gathering(free);
        }
    }
}

impl Industry {
    /// 按注册表认出集输设备；内容里没有的跳过。
    pub(crate) fn bind_stations(&mut self, registry: &dyn BlockRegistry) {
        self.station_blocks = BLOCKS
            .iter()
            .filter_map(|&(name, kind)| Some((registry.lookup(name)?, kind)))
            .collect();
        if !self.station_blocks.is_empty() {
            self.register_use(UseHandler {
                usable: |industry, pos| industry.station_at(pos).is_some(),
                act: report,
            });
        }
    }

    /// `pos` 处油井减产的原因标识，逗号分隔；没有减产为 `None`。
    pub(crate) fn well_shortfall(&self, pos: BlockPos) -> Option<String> {
        let faults = self.wells.as_ref()?.faults(pos);
        let ids: Vec<_> = faults.iter().map(|f| f.id()).collect();
        (!ids.is_empty()).then(|| ids.join(","))
    }

    /// 记下设备的增删。
    pub(crate) fn track_stations(&mut self, events: &[WorldEvent]) {
        let Some(wells) = &self.wells else {
            return;
        };
        let kind = |id: BlockId| {
            let found = self.station_blocks.iter().find(|b| b.0 == id);
            found.map(|b| b.1)
        };
        for event in events {
            if let WorldEvent::BlockChanged { pos, old, new } = *event {
                if kind(old).is_some() || kind(new).is_some() {
                    wells.set_station(pos, kind(new));
                }
            }
        }
    }

    fn station_at(&self, pos: BlockPos) -> Option<Station> {
        self.wells.as_ref()?.station_at(pos)
    }
}

/// 右键集输设备：说明它在布局里起没起作用。
fn report(industry: &mut Industry, pos: BlockPos) -> bool {
    let (Some(kind), Some(wells)) = (industry.station_at(pos), &industry.wells) else {
        return false;
    };
    let layout = wells.layout();
    let here = (pos.x, pos.z);
    let near = |spot| gathering::pipe(here, spot);
    let key = match kind {
        Station::Gathering => "ui.site.act.oil_gathering",
        Station::Pump if gathering::gathered(here, &layout) => "ui.site.act.oil_pump_linked",
        Station::Pump => "ui.site.act.oil_pump_loose",
        Station::Injection
            if wells
                .wells()
                .into_iter()
                .any(|w| (gathering::NEAREST..=gathering::SPAN_INJECTION).contains(&near(w))) =>
        {
            "ui.site.act.oil_injector_working"
        }
        Station::Injection => "ui.site.act.oil_injector_idle",
    };
    industry.set_notice(key);
    true
}
