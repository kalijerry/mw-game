//! 油气藏的钻井与增产规则：深度和压力决定钻法，开采让压力下降，增产办法各有代价。
//!
//! 只做纯计算，全部整数、只看传入的数值；设备、用料和界面由抽取一侧接。
//! 一块田的藏况只由 [`Field`] 决定，同一种子下不会变。

use crate::field::Field;

/// 一块田的藏况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservoir {
    /// 储层深度，米。
    pub depth: u32,
    /// 原始地层压力，静水压力的百分数。
    pub pressure: u32,
}

/// 泥浆配方，两种比重。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mud {
    /// 轻质泥浆，比重为 115。
    Light,
    /// 重质泥浆，比重为 145。
    Heavy,
}

impl Mud {
    /// 比重，和地层压力同一刻度。
    pub fn weight(self) -> u32 {
        match self {
            Self::Light => 115,
            Self::Heavy => 145,
        }
    }
}

/// 漏失超过这个量时进尺减半。
pub const LOSS_LIMIT: u32 = 20;

/// 用对钻头、泥浆不漏时，一个钻进周期的进尺（米）。
pub const METRES_PER_CYCLE: u32 = 200;

/// 钻头种类，对应由浅到深的三段地层。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bit {
    /// 浅层软地层钻头（深度 0 至 1199 米）。
    Soft,
    /// 中层钻头（深度 1200 至 2199 米）。
    Medium,
    /// 深层硬地层钻头（深度 2200 米及以上）。
    Hard,
}

impl Reservoir {
    /// 由田的编号推出深度（600 至 2999 米）和压力（90 至 139）。
    pub fn of(field: &Field) -> Self {
        let mix = (field.id.x as u64)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add((field.id.z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
        let mix = mix ^ (mix >> 29);
        Self {
            depth: 600 + (mix % 2400) as u32,
            pressure: 90 + ((mix >> 32) % 50) as u32,
        }
    }

    /// 泥浆比重的安全窗口（百分数，含两端）：低于下限井涌，高于上限漏失。
    pub fn mud_window(&self) -> (u32, u32) {
        (self.pressure + 5, self.pressure + 20)
    }

    /// 这一深度该用的钻头。
    pub fn bit(&self) -> Bit {
        match self.depth {
            0..=1199 => Bit::Soft,
            1200..=2199 => Bit::Medium,
            _ => Bit::Hard,
        }
    }

    /// 要下的套管层数：每满一千米多一层，每层各固一次井。
    pub fn casing_strings(&self) -> u32 {
        self.depth / 1000 + 1
    }

    /// 勘测给出的泥浆建议：轻浆压得住就用轻浆。
    pub fn advised_mud(&self) -> Mud {
        if Mud::Light.weight() >= self.mud_window().0 {
            Mud::Light
        } else {
            Mud::Heavy
        }
    }

    /// 一个钻进周期能打多少米；0 表示井涌，这一周期的料白费。
    pub fn advance_per_cycle(&self, mud: Mud, bit: Bit) -> u32 {
        match self.drill(mud.weight(), bit) {
            Drilled::Kick => 0,
            Drilled::Done { lost_mud, .. } => {
                let mut metres = METRES_PER_CYCLE;
                if bit != self.bit() {
                    metres /= 2;
                }
                if lost_mud > LOSS_LIMIT {
                    metres /= 2;
                }
                metres
            }
        }
    }

    /// 按给定泥浆和钻头打这口井的结果。
    pub fn drill(&self, mud: u32, bit: Bit) -> Drilled {
        let (low, high) = self.mud_window();
        if mud < low {
            return Drilled::Kick;
        }
        // 钻头不对也能打，但慢一倍。
        let slow = if bit == self.bit() { 1 } else { 2 };
        Drilled::Done {
            metres_ms: u64::from(self.depth) * 40 * slow,
            lost_mud: mud.saturating_sub(high),
        }
    }

    /// 剩余储量下的当前压力。开采越多压力越低。
    pub fn pressure_at(&self, reserve: u32, initial: u32) -> u32 {
        let left = u64::from(reserve.min(initial));
        (u64::from(self.pressure) * left / u64::from(initial.max(1))) as u32
    }

    /// 井口能否自喷：当前压力要顶得住液柱，越深要求越高。
    pub fn flows_naturally(&self, current: u32) -> bool {
        current >= 60 + self.depth / 100
    }
}

/// 一次钻井的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drilled {
    /// 泥浆太轻，井涌：这次作废，要重新配浆。
    Kick,
    /// 打成了。
    Done {
        /// 钻进用时，游戏毫秒。
        metres_ms: u64,
        /// 超过窗口上限的部分，按它多耗泥浆。
        lost_mud: u32,
    },
}

/// 增产办法。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// 只靠地层压力。
    Natural,
    /// 注水：稳产，含水率随累计注入升高。
    Water,
    /// 气举：要持续供气，不增加含水。
    GasLift,
    /// 压裂：头几个周期大增，之后跌到原先以下。
    Fracture,
}

/// 压裂的增产期，周期数。
pub const FRACTURE_BOOST_CYCLES: u32 = 60;

/// 井口一个周期采出的液量，分成油、气、水，毫升。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stream {
    /// 采出的原油量，毫升。
    pub oil: u32,
    /// 采出的伴生气量，毫升。
    pub gas: u32,
    /// 采出的水量，毫升。
    pub water: u32,
}

/// 按办法结算一个周期：`base` 是田给出的产量，`age` 是该办法已用的周期数。
///
/// 压力不够自喷又没上增产办法时不出液。总液量不会超过 `base` 的两倍。
pub fn produce(res: &Reservoir, current: u32, base: u32, method: Method, age: u32) -> Stream {
    let (percent, water) = match method {
        Method::Natural if !res.flows_naturally(current) => return Stream::default(),
        Method::Natural => (100, 50),
        // 含水从一成起，每二十个周期多一个百分点，最高九成。
        Method::Water => (130, (100 + age / 2).min(900)),
        Method::GasLift => (110, 50),
        Method::Fracture if age < FRACTURE_BOOST_CYCLES => (200, 100),
        Method::Fracture => (70, 100),
    };
    let liquid = (u64::from(base) * percent / 100) as u32;
    let water = (u64::from(liquid) * u64::from(water) / 1000) as u32;
    // 伴生气占液量一成，压力掉下来后气先析出、比例升到两成。
    let gas_share = if current < res.pressure / 2 { 200 } else { 100 };
    let gas = (u64::from(liquid) * gas_share / 1000) as u32;
    Stream {
        oil: liquid - water - gas,
        gas,
        water,
    }
}

/// 注水井含水每升高一档，可用产量的下限百分数。
pub const WATER_FLOOR: u32 = 40;

/// 抽油机按某种办法从这块田取液时，每周期产量的百分数；0 表示出不了液。
/// `age` 是这口井用这种办法已经采过的周期数。
///
/// 超出 100 的部分同样从储量里扣，所以增产也让田衰减得更快。
/// 注水井含水越来越高，每两个周期可用产量掉一个百分点；压裂过了增产期就低于原产量。
pub fn lift_percent(res: &Reservoir, current: u32, method: Method, age: u32) -> u32 {
    match method {
        Method::Natural if !res.flows_naturally(current) => 0,
        Method::Natural => 100,
        Method::Water => 130u32.saturating_sub(age / 2).max(WATER_FLOOR),
        Method::GasLift => 110,
        Method::Fracture if age < FRACTURE_BOOST_CYCLES => 200,
        Method::Fracture => 70,
    }
}

/// 同一块田上打了 `wells` 口井时能采出的储量百分数：井越密，总采收越低。
pub fn recovery_percent(wells: u32) -> u32 {
    100u32
        .saturating_sub(wells.saturating_sub(1).saturating_mul(8))
        .max(60)
}
