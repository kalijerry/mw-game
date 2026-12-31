//! 眩光、鬼影、光斑、星芒、光环、污渍、雾化眩光和点扩散的设置与说明。
//!
//! 画法做好后放在 `optics/` 里，实现 [`LensPass`](crate::lens::LensPass)，
//! 装进 [`Slot`](crate::lens::Slot) 的三个位置，不用改后处理的主流程。
use crate::caps::{Channel, Channels};
use crate::lens::{LensSpec, Slot};

/// 高级镜头的强度，都是 0 关闭、1 标准。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Optics {
    /// 日月眩光。
    pub flare: f32,
    /// 镜片之间反射出的鬼影。
    pub ghosts: f32,
    /// 亮点光斑。
    pub light_spots: f32,
    /// 星芒。
    pub starburst: f32,
    /// 光环。
    pub halo: f32,
    /// 镜头污渍。
    pub dirt: f32,
    /// 雾化眩光。
    pub haze_glare: f32,
    /// 点扩散。
    pub point_spread: f32,
}

impl Optics {
    /// 有没有开着的。都关着时三个位置一个也不跑。
    pub fn any(&self) -> bool {
        *self != Self::default()
    }
}

/// 日月类要看深度才知道有没有被挡住。
const SKY: Channels = Channels::of(&[Channel::LinearColor, Channel::Depth]);
/// 亮点类只从线性颜色里找。
const BRIGHT: Channels = Channels::of(&[Channel::LinearColor]);

const fn spec(key: &'static str, needs: Channels) -> LensSpec {
    LensSpec {
        slot: Some(Slot::Optics),
        ..LensSpec::planned(key, needs)
    }
}

/// 这一组各项的说明。接上实现后把那一项的 `ready` 改成真。
pub const SPECS: [LensSpec; 8] = [
    LensSpec {
        on: |s| s.optics.flare > 0.,
        ..spec("flare", SKY)
    },
    LensSpec {
        on: |s| s.optics.ghosts > 0.,
        ..spec("ghosts", SKY)
    },
    LensSpec {
        on: |s| s.optics.light_spots > 0.,
        ..spec("light_spots", BRIGHT)
    },
    LensSpec {
        on: |s| s.optics.starburst > 0.,
        ..spec("starburst", BRIGHT)
    },
    LensSpec {
        on: |s| s.optics.halo > 0.,
        ..spec("halo", BRIGHT)
    },
    LensSpec {
        on: |s| s.optics.dirt > 0.,
        ..spec("dirt", BRIGHT)
    },
    LensSpec {
        on: |s| s.optics.haze_glare > 0.,
        ..spec("haze_glare", BRIGHT)
    },
    LensSpec {
        on: |s| s.optics.point_spread > 0.,
        ..spec("point_spread", BRIGHT)
    },
];
