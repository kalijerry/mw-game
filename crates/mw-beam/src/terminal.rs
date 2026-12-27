//! 各种终端各自要什么束。

use crate::{Beam, Particle};

/// 束流（分时以后）低于这个千分比，终端开不了工。
pub const MIN_INTENSITY: u32 = 300;

/// 束线末端接的装置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terminal {
    /// 离子注入：低能质子，太高会打穿。
    Implant,
    /// 同步光曝光：环里的电子。
    Lithography,
    /// 同位素生产：中能质子。
    Isotope,
    /// 中子照相：高能质子打靶出中子。
    Radiography,
    /// 重核靶站：较高能的质子轰击重元素靶，太高会把靶核打碎。
    Heavy,
    /// 反物质打靶：和中子照相要一样的束。
    Antimatter,
}

/// 终端用不上这束的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    /// 粒子不对。
    WrongParticle,
    /// 要从储存环引出。
    NeedsRing,
    /// 能量不够。
    TooSoft {
        /// 至少要多少兆电子伏。
        least: u32,
    },
    /// 能量过高。
    TooHard {
        /// 最多多少兆电子伏。
        most: u32,
    },
    /// 剩下的束太少，先去调聚焦。
    TooWeak,
}

impl Terminal {
    /// （要的粒子，最低能量，最高能量）。
    fn wants(self) -> (Particle, u32, u32) {
        match self {
            Terminal::Implant => (Particle::Proton, 10, 60),
            Terminal::Lithography => (Particle::Electron, 100, u32::MAX),
            Terminal::Isotope => (Particle::Proton, 80, 200),
            Terminal::Heavy => (Particle::Proton, 200, 300),
            Terminal::Radiography | Terminal::Antimatter => (Particle::Proton, 300, u32::MAX),
        }
    }

    /// 这束能让终端开几成工（千分比）。
    pub fn rate(self, beam: &Beam) -> Result<u32, Reject> {
        let (particle, least, most) = self.wants();
        if beam.particle != particle {
            return Err(Reject::WrongParticle);
        }
        if self == Terminal::Lithography && !beam.from_ring {
            return Err(Reject::NeedsRing);
        }
        if beam.energy < least {
            return Err(Reject::TooSoft { least });
        }
        if beam.energy > most {
            return Err(Reject::TooHard { most });
        }
        if beam.intensity < MIN_INTENSITY {
            return Err(Reject::TooWeak);
        }
        Ok(beam.intensity)
    }
}

/// 一条束线分时给 `terminals` 个终端时每个拿到几成；不够 [`MIN_INTENSITY`] 就谁也开不了。
/// 零个按一个算。
pub fn shared(rate: u32, terminals: u32) -> Result<u32, Reject> {
    let each = rate / terminals.max(1);
    if each < MIN_INTENSITY {
        return Err(Reject::TooWeak);
    }
    Ok(each)
}
