//! 通缆后的爬升器班次：装一舱货上行到轨道站交付，再空车下来。

use mw_tether::{Climber, Direction, Trip};
use mw_world::BlockPos;

use crate::site::{AnchorIo, State};

/// 一舱货的重量，公斤（暂定）。
pub const POD_KG: u32 = 10_000;

/// 爬升器能往轨道站送的货舱。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pod {
    /// 电池舱。
    Power,
    /// 水舱。
    Water,
}

/// 正在跑的一班车。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Haul {
    pub(crate) pod: Pod,
    /// 从发车起走过的毫秒：先上行，交货后下行。
    pub(crate) ms: u64,
}

/// 单程毫秒。
pub(crate) fn one_way(segments: u32) -> u64 {
    let trip = Trip {
        climber: Climber::Freight,
        direction: Direction::Up,
        cargo_kg: POD_KG,
        departed_ms: 0,
    };
    trip.arrives_ms(segments)
}

impl State {
    /// 上行时耗电，下行和等货不耗电。
    pub(crate) fn hauling_up(&self) -> bool {
        let top = one_way(self.cable.anchor().segments());
        self.haul.is_some_and(|h| h.ms < top)
    }

    /// 通缆后按游戏时间跑车；分几步推进结果一致。
    pub(crate) fn run(&mut self, at: BlockPos, mut left: u64, io: &mut dyn AnchorIo) {
        if !self.climber {
            self.climber = io.take_climber(at);
        }
        let top = one_way(self.cable.anchor().segments());
        while self.climber && left > 0 {
            if self.haul.is_none() {
                self.haul = io.take_pod(at).map(|pod| Haul { pod, ms: 0 });
            }
            let Some(haul) = self.haul.as_mut() else {
                break;
            };
            let up = haul.ms < top;
            if up && !self.powered {
                break;
            }
            let end = if up { top } else { top * 2 };
            let step = left.min(end - haul.ms);
            left -= step;
            haul.ms += step;
            if haul.ms == top {
                io.deliver(haul.pod);
            } else if haul.ms == top * 2 {
                self.haul = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mw_tether::Anchor;

    use super::*;

    struct Yard {
        pods: u32,
        delivered: u32,
    }

    impl AnchorIo for Yard {
        fn take_segment(&mut self, _: BlockPos) -> bool {
            false
        }
        fn take_climber(&mut self, _: BlockPos) -> bool {
            true
        }
        fn take_pod(&mut self, _: BlockPos) -> Option<Pod> {
            self.pods = self.pods.checked_sub(1)?;
            Some(Pod::Water)
        }
        fn deliver(&mut self, _: Pod) {
            self.delivered += 1;
        }
    }

    fn anchored() -> State {
        let mut s = State::new(Anchor::Plain);
        (0..Anchor::Plain.segments()).for_each(|_| s.lower_one());
        s
    }

    #[test]
    fn each_pod_is_delivered_once_however_time_is_cut() {
        let top = one_way(Anchor::Plain.segments());
        for step in [top * 6, 7_000] {
            let mut s = anchored();
            let mut yard = Yard {
                pods: 2,
                delivered: 0,
            };
            for _ in 0..(top * 6).div_ceil(step) {
                s.run(BlockPos::new(0, 0, 0), step, &mut yard);
            }
            assert_eq!((yard.pods, yard.delivered), (0, 2));
            assert!(s.haul.is_none());
        }
    }

    #[test]
    fn no_power_stops_the_way_up_but_not_the_way_down() {
        let top = one_way(Anchor::Plain.segments());
        let mut s = anchored();
        let mut yard = Yard {
            pods: 1,
            delivered: 0,
        };
        let at = BlockPos::new(0, 0, 0);
        s.run(at, 1_000, &mut yard);
        s.powered = false;
        s.run(at, top, &mut yard);
        assert_eq!(yard.delivered, 0);
        s.powered = true;
        s.run(at, top, &mut yard);
        s.powered = false;
        s.run(at, top, &mut yard);
        assert_eq!(yard.delivered, 1);
        assert!(s.haul.is_none());
    }
}
