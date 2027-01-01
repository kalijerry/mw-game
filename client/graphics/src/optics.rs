//! 眩光、鬼影、光斑、星芒、光环、污渍、雾化眩光和点扩散的设置与说明。
//!
//! 画法在 `optics/` 里，[`install`] 装进 [`Slot`](crate::lens::Slot) 的三个位置。
mod compose;
mod frame;
mod highlights;
mod kit;
pub mod lenses;
mod point;
mod pyramid;
mod star;
mod visibility;
mod wide;

use crate::caps::{Channel, Channels};
use crate::lens::{LensSpec, Slot};
use crate::Renderer;
pub use lenses::OpticalLens;

#[cfg(test)]
pub(crate) use kit::shader_sources;

/// 三步通道装进渲染器的镜头。建管线时显卡报错就返回原因，一个也不装。
pub fn install(renderer: &mut Renderer) -> Result<(), String> {
    let result = renderer
        .set_lens_pass(Slot::Visibility, |d| {
            Box::new(visibility::Visibility::new(d))
        })
        .and_then(|()| {
            renderer.set_lens_pass(Slot::Highlights, |d| {
                Box::new(highlights::Highlights::new(d))
            })
        })
        .and_then(|()| {
            renderer.set_lens_pass(Slot::Optics, |d| Box::new(compose::Compose::new(d)))
        });
    if result.is_err() {
        for slot in Slot::ALL {
            renderer.remove_lens_pass(slot);
        }
    }
    result
}

/// 不经过渲染器直接装到一组镜头位置上，离屏工具和测试用。
pub fn passes(device: &wgpu::Device) -> [(Slot, Box<dyn crate::lens::LensPass>); 3] {
    [
        (
            Slot::Visibility,
            Box::new(visibility::Visibility::new(device)),
        ),
        (
            Slot::Highlights,
            Box::new(highlights::Highlights::new(device)),
        ),
        (Slot::Optics, Box::new(compose::Compose::new(device))),
    ]
}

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
        ready: true,
        ..LensSpec::planned(key, needs)
    }
}

/// 这一组各项的说明。
pub const SPECS: [LensSpec; 10] = [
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
    LensSpec {
        on: |s| s.optical.enabled,
        ready: true,
        ..LensSpec::planned("optical_lens_preset", BRIGHT)
    },
    LensSpec {
        on: |s| s.optical.warp_active(),
        ready: true,
        ..LensSpec::planned("optical_warp", BRIGHT)
    },
];
