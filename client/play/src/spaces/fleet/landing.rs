//! 联机进场或被传送后，先等服务端说完落点附近有哪些载具再落脚。
//!
//! 换位置时手里的载具全部作废，新的一份要一个来回才到。落点在甲板上时，
//! 这段时间里照常下落会直接穿过甲板。
use crate::game::VoxelGame;
use mw_fleet::VehicleFrame;
use std::time::{Duration, Instant};

/// 区块到齐后最多再等这么久，免得服务端不答时一直悬着。
const PATIENCE: Duration = Duration::from_secs(1);

/// 落脚前等到哪一步。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Landing {
    /// 不用等。
    #[default]
    Done,
    /// 刚换了位置，区块还没到齐。
    Moved,
    /// 区块齐了，等到这一刻为止。
    Until(Instant),
}

impl VoxelGame {
    /// 装上服务端给的新位置之后调用：附近的载具到手之前人停在原处。
    pub fn await_vehicles(&mut self) {
        if let Some(yard) = self.dim.spaces.yard.as_mut() {
            yard.online.landing = Landing::Moved;
        }
    }

    /// 不在等载具：人已经能动了。没在等区块时才说得准。
    pub fn landed(&self) -> bool {
        let yard = self.dim.spaces.yard.as_ref();
        yard.is_none_or(|y| y.online.landing == Landing::Done)
    }

    /// 还要不要停着等。区块到齐后每帧问一次。
    pub(crate) fn awaiting_vehicles(&mut self) -> bool {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return false;
        };
        let landing = &mut yard.online.landing;
        let now = Instant::now();
        if *landing == Landing::Moved {
            *landing = Landing::Until(now + PATIENCE);
        }
        if matches!(*landing, Landing::Until(end) if now >= end) {
            *landing = Landing::Done;
        }
        *landing != Landing::Done
    }

    /// 收下一份名单后：说到的每辆都有方块了，就可以落脚。
    ///
    /// 区块到齐之前收到的可能还是旧位置那份，不算。
    pub(super) fn settle_on(&mut self, frame: &VehicleFrame) {
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return;
        };
        let known = yard.online.playback.known();
        let have = |key| known.iter().any(|(k, _)| *k == key);
        let waiting = matches!(yard.online.landing, Landing::Until(_));
        if waiting && frame.vehicles.iter().all(|v| have(v.key)) {
            yard.online.landing = Landing::Done;
        }
    }
}
