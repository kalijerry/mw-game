//! 炮塔拼装：一个座圈，座圈正下方一个装填位，座圈上一层向外直排的炮管。

use crate::angle::{Angle, DEGREE};
use crate::spec::Caliber;

/// 炮塔部件的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    /// 座圈。
    Ring,
    /// 一节炮管。
    Barrel,
    /// 装填位。
    Loader,
}

/// 船体上的一个炮塔部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// 种类。
    pub kind: PartKind,
    /// 口径。
    pub caliber: Caliber,
    /// 船体局部格。
    pub cell: [i32; 3],
}

/// 炮塔静止时炮管指向的船体方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// `+x`。
    PosX,
    /// `+z`。
    PosZ,
    /// `-x`。
    NegX,
    /// `-z`。
    NegZ,
}

impl Facing {
    const ALL: [Self; 4] = [Self::PosX, Self::PosZ, Self::NegX, Self::NegZ];

    /// 这个朝向的方位角。
    #[must_use]
    pub const fn yaw(self) -> Angle {
        match self {
            Self::PosX => 0,
            Self::PosZ => 90 * DEGREE,
            Self::NegX => 180 * DEGREE,
            Self::NegZ => 270 * DEGREE,
        }
    }

    const fn step(self) -> [i32; 2] {
        match self {
            Self::PosX => [1, 0],
            Self::PosZ => [0, 1],
            Self::NegX => [-1, 0],
            Self::NegZ => [0, -1],
        }
    }
}

/// 部件拼不成炮塔的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssembleError {
    /// 没有座圈，或不止一个。
    Ring,
    /// 座圈正下方没有装填位。
    Loader,
    /// 炮管没有接在座圈上方一格的旁边，或两个方向都有。
    Barrel,
    /// 炮管节数不在这一档口径的范围内。
    BarrelLength,
    /// 口径不一致。
    Caliber,
    /// 有多余的部件。
    Stray,
}

/// 一座拼好的炮塔。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mount {
    ring: [i32; 3],
    facing: Facing,
    barrel: u32,
    caliber: Caliber,
}

impl Mount {
    /// 从已核实的炮塔快照还原预画所需的几何，以座圈为局部原点。
    #[must_use]
    pub fn preview(caliber: Caliber, facing: Facing, barrel: u32) -> Option<Self> {
        let spec = caliber.spec();
        (spec.min_barrel..=spec.max_barrel)
            .contains(&barrel)
            .then_some(Self {
                ring: [0; 3],
                facing,
                barrel,
                caliber,
            })
    }

    /// 把一组部件拼成炮塔。
    ///
    /// # Errors
    ///
    /// 部件缺失、多余、口径混用或炮管长度不对时返回 [`AssembleError`]。
    pub fn assemble(parts: &[Part]) -> Result<Self, AssembleError> {
        let mut rings = parts.iter().filter(|p| p.kind == PartKind::Ring);
        let (Some(ring), None) = (rings.next(), rings.next()) else {
            return Err(AssembleError::Ring);
        };
        let Part { caliber, cell, .. } = *ring;
        if parts.iter().any(|p| p.caliber != caliber) {
            return Err(AssembleError::Caliber);
        }
        let has = |kind, at| parts.iter().any(|p| p.kind == kind && p.cell == at);
        if !has(PartKind::Loader, [cell[0], cell[1] - 1, cell[2]]) {
            return Err(AssembleError::Loader);
        }
        let barrel_at = |facing: Facing, k: i32| {
            let [dx, dz] = facing.step();
            [cell[0] + dx * k, cell[1] + 1, cell[2] + dz * k]
        };
        let mut facings = Facing::ALL
            .into_iter()
            .filter(|f| has(PartKind::Barrel, barrel_at(*f, 1)));
        let (Some(facing), None) = (facings.next(), facings.next()) else {
            return Err(AssembleError::Barrel);
        };
        let spec = caliber.spec();
        let mut barrel = 1;
        while barrel <= spec.max_barrel
            && has(PartKind::Barrel, barrel_at(facing, barrel as i32 + 1))
        {
            barrel += 1;
        }
        if barrel < spec.min_barrel || barrel > spec.max_barrel {
            return Err(AssembleError::BarrelLength);
        }
        if parts.len() != barrel as usize + 2 {
            return Err(AssembleError::Stray);
        }
        Ok(Self {
            ring: cell,
            facing,
            barrel,
            caliber,
        })
    }

    /// 口径。
    #[must_use]
    pub const fn caliber(&self) -> Caliber {
        self.caliber
    }

    /// 静止朝向。
    #[must_use]
    pub const fn facing(&self) -> Facing {
        self.facing
    }

    /// 炮管节数。
    #[must_use]
    pub const fn barrel(&self) -> u32 {
        self.barrel
    }

    /// 初速（格每秒），炮管越长越快。
    #[must_use]
    pub fn muzzle_speed(&self) -> f64 {
        let spec = self.caliber.spec();
        spec.base_speed + spec.speed_per_barrel * f64::from(self.barrel)
    }

    /// 每步回转毫度，炮管越长越慢。
    #[must_use]
    pub fn traverse_rate(&self) -> Angle {
        let spec = self.caliber.spec();
        spec.base_traverse - spec.traverse_per_barrel * self.barrel as i32
    }

    /// 俯仰轴心的船体局部位置：座圈上一格的中心。
    #[must_use]
    pub fn pivot(&self) -> [f64; 3] {
        let [x, y, z] = self.ring;
        [f64::from(x) + 0.5, f64::from(y) + 1.5, f64::from(z) + 0.5]
    }

    /// 出膛点到轴心的距离。
    #[must_use]
    pub fn reach(&self) -> f64 {
        f64::from(self.barrel) + 0.5
    }

    /// 某格是否属于这座炮塔（含轴心所在的炮塔罩格）。
    #[must_use]
    pub fn owns(&self, cell: [i32; 3]) -> bool {
        let [x, y, z] = self.ring;
        let [dx, dz] = self.facing.step();
        if cell == [x, y, z] || cell == [x, y - 1, z] {
            return true;
        }
        (0..=self.barrel as i32).any(|k| cell == [x + dx * k, y + 1, z + dz * k])
    }
}
