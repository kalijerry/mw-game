//! 油田地面集输的现场接线：方块增删告诉井账，右键设备说一句它接得怎么样。
//!
//! 单机与服务端共用这一层；规则在 `mw_fluidfield::gathering`。

use crate::{Industry, UseHandler};
use mw_fluidfield::gathering::{self, Station};
use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};

const BLOCKS: [(&str, Station); 3] = [
    ("base:oil_gathering_station", Station::Gathering),
    ("base:oil_pump_station", Station::Pump),
    ("base:water_injection_station", Station::Injection),
];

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
