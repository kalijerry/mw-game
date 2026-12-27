//! 无线件的页面：天线看链路，终端放开遥控，控制台看远端。

use super::FactoryHost;
use mw_coord::Coord;
use mw_world::BlockPos;

impl FactoryHost {
    pub(super) fn radio_page(
        &self,
        at: BlockPos,
        allowed: impl Fn([Coord; 3]) -> bool,
    ) -> Option<Vec<u8>> {
        let radio = &self.state.radio;
        if let Some(state) = radio.antenna(at) {
            return Some(mw_packs::radio_antenna_page(&state).encode());
        }
        if let Some(open) = radio.terminal(at) {
            return Some(mw_packs::radio_terminal_page(open).encode());
        }
        if !radio.is_console(at) {
            return None;
        }
        let stations = self
            .state
            .radio_remotes(at, &allowed)
            .into_iter()
            .map(|(remote, machines)| {
                let spot = remote.at;
                let survey = remote.payload == mw_radio::Payload::Survey;
                let cavity = survey
                    .then(|| mw_factory_host::cavity_below(&self.mirror, spot))
                    .flatten()
                    .map(|c| [c.x, c.y, c.z]);
                let power = self.state.radio_power(spot, &allowed);
                mw_packs::RadioStation {
                    remote,
                    machines,
                    cavity,
                    power,
                }
            })
            .collect::<Vec<_>>();
        Some(mw_packs::radio_console_page(&stations, mw_factory_host::RADIO_BUTTONS).encode())
    }
}
