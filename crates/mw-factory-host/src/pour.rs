//! 供液口和受液口：两个口面对面时，供液口里的液体按拍送进受液口。
//!
//! 口本身是一只小储罐，流体管、储罐窗口、存档和搬家都照普通储罐对待它。哪两个口对上由 `mw-fleet`
//! 给出，送多少由这里定。结果是一份 [`Current`] 清单：单机直接改，服务端先记日志再改。

use crate::current::Current;
use crate::FactoryState;
use mw_world::BlockPos;

/// 供液口的方块名，朝北；另外三个朝向带后缀。
pub const DOCK_FLUID_OUT: &str = "base:dock_fluid_out";
/// 受液口的方块名，朝北；另外三个朝向带后缀。
pub const DOCK_FLUID_IN: &str = "base:dock_fluid_in";
/// 每隔多久送一次，毫秒，按游戏时间的整倍数算。和送货同一个拍子。
pub const POUR_PERIOD_MS: u64 = 400;
/// 每对口一次最多送多少毫升，合每秒 10 升（待平衡）。
pub const POUR_ML: u32 = 4_000;
/// 一帧很长时最多补几次，再多也装不进一只口。
const CATCH_UP: u64 = 4;

/// 一个流体对接口朝哪边、是供液还是受液。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidPort {
    /// 口朝着的方向。
    pub toward: [i32; 3],
    /// 供液口为真，受液口为假。
    pub sends: bool,
}

/// 方块名对应的流体对接口；不是就返回 `None`。
#[must_use]
pub fn fluid_port(name: &str) -> Option<FluidPort> {
    let out = name.strip_prefix(DOCK_FLUID_OUT);
    let sends = out.is_some();
    let toward = match out.or_else(|| name.strip_prefix(DOCK_FLUID_IN))? {
        "" => [0, 0, -1],
        ":east" => [1, 0, 0],
        ":south" => [0, 0, 1],
        ":west" => [-1, 0, 0],
        _ => return None,
    };
    Some(FluidPort { toward, sends })
}

/// 送液的拍子。只看游戏时间，和帧率无关；不存档，刚读档时从下一拍开始。
#[derive(Clone, Copy, Debug, Default)]
pub struct PourClock(Option<u64>);

impl PourClock {
    /// 走到 `now_ms`，返回这段时间里过了几拍。
    pub fn beats(&mut self, now_ms: u64) -> u32 {
        let beat = now_ms / POUR_PERIOD_MS;
        let last = self.0.replace(beat).unwrap_or(beat);
        beat.saturating_sub(last).min(CATCH_UP) as u32
    }
}

impl FactoryState {
    /// 过了 `beats` 拍，`met` 里的每对（供液口，受液口）各送多少。空的、满的、装着别种液体的不送。
    ///
    /// `allows` 说明第一个口能不能动第二个口里的东西，两个方向都要准。
    #[must_use]
    pub fn pours(
        &self,
        met: &[(BlockPos, BlockPos)],
        beats: u32,
        allows: impl Fn(BlockPos, BlockPos) -> bool,
    ) -> Vec<Current> {
        let most = POUR_ML.saturating_mul(beats);
        let pour = |&(from, to): &(BlockPos, BlockPos)| {
            let ml = self.tanks.fits(from, to, most);
            let open = ml > 0 && allows(from, to) && allows(to, from);
            open.then_some(Current::Pour { from, to, ml })
        };
        met.iter().filter_map(pour).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_do_not_depend_on_the_frame_length() {
        let count = |step: u64| {
            let mut clock = PourClock::default();
            clock.beats(100);
            (1..=6000 / step)
                .map(|i| clock.beats(100 + i * step))
                .sum::<u32>()
        };
        assert_eq!(count(10), 15);
        assert_eq!(count(50), 15);
        assert_eq!(count(1000), 15);
    }

    #[test]
    fn names_tell_which_way_a_port_faces() {
        let east = fluid_port("base:dock_fluid_out:east").unwrap();
        assert_eq!((east.toward, east.sends), ([1, 0, 0], true));
        assert!(!fluid_port("base:dock_fluid_in").unwrap().sends);
        assert_eq!(fluid_port("base:dock_in"), None);
        assert_eq!(fluid_port("base:dock_fluid_in:up"), None);
    }
}
