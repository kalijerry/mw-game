//! 吊装：起重量随伸出距离按力矩递减，超了换大吊机或两台抬吊。

/// 两台抬吊时每台只能按额定的这个百分数用。
pub const TANDEM_PERCENT: u32 = 80;

/// 一台吊机。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crane {
    /// 最大起重量，吨。
    pub max_tonnes: u32,
    /// 起重力矩，吨·格。
    pub moment: u32,
    /// 支腿占的半径，格；件不能就位在这个圈里面。
    pub footing: u32,
    /// 臂长能伸到多远，格。
    pub reach: u32,
}

impl Crane {
    /// 伸出 `distance` 格时能吊几吨；够不着或站得太近时为零。
    pub fn capacity_at(self, distance: u32) -> u32 {
        if distance <= self.footing || distance > self.reach {
            return 0;
        }
        self.max_tonnes.min(self.moment / distance)
    }
}

/// 可行的吊法。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiftPlan {
    /// 这个位置一共能吊几吨。
    pub capacity: u32,
    /// 余量，吨。
    pub spare: u32,
}

/// 吊不了的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiftRefusal {
    /// 没给吊机。
    NoCrane,
    /// 超过两台。
    TooMany,
    /// 第几台够不着，或支腿压在就位点上。
    OutOfReach(usize),
    /// 合起来也不够。
    Overload { need: u32, have: u32 },
}

/// 用一台或两台吊机吊 `tonnes` 吨。`cranes` 里是每台吊机和它到就位点的距离。
pub fn lift(tonnes: u32, cranes: &[(Crane, u32)]) -> Result<LiftPlan, LiftRefusal> {
    let percent = match cranes.len() {
        0 => return Err(LiftRefusal::NoCrane),
        1 => 100,
        2 => TANDEM_PERCENT,
        _ => return Err(LiftRefusal::TooMany),
    };
    let mut capacity = 0u32;
    for (i, &(crane, distance)) in cranes.iter().enumerate() {
        let one = crane.capacity_at(distance);
        if one == 0 {
            return Err(LiftRefusal::OutOfReach(i));
        }
        let used = u64::from(one) * u64::from(percent) / 100;
        capacity = capacity.saturating_add(used as u32);
    }
    if capacity < tonnes {
        return Err(LiftRefusal::Overload {
            need: tonnes,
            have: capacity,
        });
    }
    Ok(LiftPlan {
        capacity,
        spare: capacity - tonnes,
    })
}
