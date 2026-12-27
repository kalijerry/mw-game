//! 致密核的分级压制与约束烧结：应力、裂坯、取向、缺陷和回压，全部按条件算死。
//!
//! 粉装进粉套，分级加压；每一级都攒应力，级间去应力能放掉一些。应力超过上限坯就裂，
//! 大部分粉能收回来。压好的坯再在约束场里定取向、烧结，缺陷少的直接出核，多一点的
//! 回压一次，太多的散回粉。时间单位是游戏整秒；粉和坯的去留由调用方处理。

mod press;
mod sinter;

pub use press::{Pace, Press, PressEvent, PressPlan, PressRig};
pub use sinter::{Aim, Sinter, SinterEvent, SinterRig, Verdict, REPRESS_SECS};

/// 五族原料，前处理各走各的。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// 金属：气流分级，再用氢去氧。
    Metal,
    /// 晶体：酸洗。
    Crystal,
    /// 矿物：水里淘析。
    Mineral,
    /// 聚合物：液氮冷磨。
    Polymer,
    /// 能源物质：酸洗脱灰。
    Energy,
}

/// 一种能压成致密核的原料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    /// 致密核键名里的那一段。
    pub key: &'static str,
    /// 哪一族。
    pub family: Family,
    /// 一颗核要多少净粉。
    pub clean: u32,
    /// 除储能向外，还有哪个取向有设备认。
    pub aim: Option<Aim>,
}

const fn material(key: &'static str, family: Family, clean: u32, aim: Option<Aim>) -> Material {
    Material {
        key,
        family,
        clean,
        aim,
    }
}

/// 全部原料；存档和按钮按这里的次序记，只能往后加。
pub const MATERIALS: [Material; 13] = [
    material("iron", Family::Metal, 1_000, Some(Aim::Bearing)),
    material("copper", Family::Metal, 1_000, Some(Aim::Bearing)),
    material("tin", Family::Metal, 1_000, Some(Aim::Thermal)),
    material("zinc", Family::Metal, 1_000, Some(Aim::Thermal)),
    material("lead", Family::Metal, 1_000, None),
    material("nickel", Family::Metal, 1_000, Some(Aim::Thermal)),
    material("gold", Family::Metal, 200, Some(Aim::Thermal)),
    material("quartz", Family::Crystal, 500, Some(Aim::Bearing)),
    material("red_crystal", Family::Crystal, 500, None),
    material("basalt", Family::Mineral, 500, None),
    material("sulfur", Family::Mineral, 500, None),
    material("resin", Family::Polymer, 500, None),
    material("coal", Family::Energy, 1_000, Some(Aim::Bearing)),
];

impl Material {
    /// 压一个坯要多少粉；`pure` 是净粉，否则是普通粉，要两倍半。
    pub const fn powder(&self, pure: bool) -> u32 {
        match pure {
            true => self.clean,
            false => self.clean * 5 / 2,
        }
    }

    /// 坯裂了或烧废了收回多少普通粉：净粉那份的八成。
    pub const fn scrap(&self) -> u32 {
        self.clean * 4 / 5
    }

    /// 这种料能不能按 `aim` 烧。储能向都行，另两种只有认它的设备才烧。
    pub fn takes(&self, aim: Aim) -> bool {
        aim == Aim::Storage || self.aim == Some(aim)
    }
}
