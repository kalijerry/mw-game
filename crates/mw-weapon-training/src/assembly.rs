//! 潮汐港器材箱。装配只提供出口条件，不持有弹药、席位或发射指令。

use crate::{Device, Gate, Side, Training};

/// 零件数量，依次为座、核、导轨、供料口、散热片。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts([u8; 5]);

impl Parts {
    /// 开箱时的全部多格零件。
    pub const FULL: Self = Self([2, 2, 4, 2, 2]);

    /// 依次读取座、核、导轨、供料口、散热片。
    pub fn counts(self) -> [u8; 5] {
        self.0
    }

    fn take(&mut self, cost: Self) -> Result<(), AssemblyError> {
        let mut next = *self;
        for (stock, n) in next.0.iter_mut().zip(cost.0) {
            *stock = stock.checked_sub(n).ok_or(AssemblyError::Shortage)?;
        }
        *self = next;
        Ok(())
    }

    fn put(&mut self, parts: Self) {
        for (stock, n) in self.0.iter_mut().zip(parts.0) {
            *stock += n;
        }
    }
}

/// 手持与墙孔是随箱成品，不占用多格零件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// 手持练习器。
    Handheld,
    /// 单格墙孔机关。
    Wall,
    /// 一门四节长炮。
    Long,
    /// 两门各两节的短炮。
    Twin,
}

impl Layout {
    fn device(self) -> Device {
        match self {
            Self::Handheld => Device::Handheld,
            Self::Wall | Self::Long => Device::Wall,
            Self::Twin => Device::Twin,
        }
    }

    fn lengths(self) -> [usize; 2] {
        match self {
            Self::Handheld | Self::Wall => [0, 0],
            Self::Long => [4, 0],
            Self::Twin => [2, 2],
        }
    }
}

/// 器材操作失败时保留原装配和箱内余量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssemblyError {
    /// 须先拆回当前器材。
    Occupied,
    /// 尚未选装器材。
    Empty,
    /// 该侧不存在指定节号。
    NoSlot,
    /// 缺少实物零件。
    Shortage,
    /// 当前训练局的出口类型与装配不符。
    WrongDevice,
}

/// 从核心向外数到的第一处故障，节号从一开始。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// 此处缺一节。
    Missing(usize),
    /// 此处朝向核心。
    Reversed(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rail {
    Forward,
    Reverse,
    Missing,
}

#[derive(Debug)]
struct Mount {
    layout: Layout,
    rails: [Vec<Rail>; 2],
}

impl Mount {
    // 每条非空轨道各占一座、一核、一口，每两个插槽配一片。
    // 取下单节导轨不拆散热片。
    fn parts(&self) -> Parts {
        let mut parts = Parts([0; 5]);
        for row in &self.rails {
            if !row.is_empty() {
                let installed = row.iter().filter(|&&r| r != Rail::Missing).count();
                parts.put(Parts([1, 1, installed as u8, 1, (row.len() / 2) as u8]));
            }
        }
        parts
    }
}

/// 一箱实物和当前选装的器材。改装前先拆回。
#[derive(Debug)]
pub struct Kit {
    stock: Parts,
    mount: Option<Mount>,
}

impl Default for Kit {
    fn default() -> Self {
        Self::new()
    }
}

impl Kit {
    /// 开一箱，尚未选装。
    pub fn new() -> Self {
        Self {
            stock: Parts::FULL,
            mount: None,
        }
    }

    /// 按实际插槽装入正向导轨，一次扣齐整套零件。
    pub fn build(&mut self, layout: Layout) -> Result<(), AssemblyError> {
        if self.mount.is_some() {
            return Err(AssemblyError::Occupied);
        }
        let mount = Mount {
            layout,
            rails: layout.lengths().map(|n| vec![Rail::Forward; n]),
        };
        self.stock.take(mount.parts())?;
        self.mount = Some(mount);
        Ok(())
    }

    /// 只退仍在架上的零件。空架再拆返回假。
    pub fn dismantle(&mut self) -> bool {
        let Some(mount) = self.mount.take() else {
            return false;
        };
        self.stock.put(mount.parts());
        true
    }

    /// 尚未使用的多格零件。
    pub fn remaining(&self) -> Parts {
        self.stock
    }

    /// 长炮沿用固定单口设备的训练规则。
    pub fn device(&self) -> Option<Device> {
        self.mount.as_ref().map(|m| m.layout.device())
    }

    /// 取下或补回指定导轨。补回默认朝外，重复同一操作不会重复扣退。
    pub fn set_installed(
        &mut self,
        side: Side,
        number: usize,
        installed: bool,
    ) -> Result<(), AssemblyError> {
        let slot = Self::slot(&mut self.mount, side, number)?;
        let rail = Parts([0, 0, 1, 0, 0]);
        match (*slot, installed) {
            (Rail::Missing, true) => {
                self.stock.take(rail)?;
                *slot = Rail::Forward;
            }
            (Rail::Forward | Rail::Reverse, false) => {
                self.stock.put(rail);
                *slot = Rail::Missing;
            }
            _ => {}
        }
        Ok(())
    }

    fn slot(
        mount: &mut Option<Mount>,
        side: Side,
        number: usize,
    ) -> Result<&mut Rail, AssemblyError> {
        let mount = mount.as_mut().ok_or(AssemblyError::Empty)?;
        let index = number.checked_sub(1).ok_or(AssemblyError::NoSlot)?;
        mount.rails[side.index()]
            .get_mut(index)
            .ok_or(AssemblyError::NoSlot)
    }

    /// 翻转已有导轨。节号从核心旁的一开始。
    pub fn set_reversed(
        &mut self,
        side: Side,
        number: usize,
        reversed: bool,
    ) -> Result<(), AssemblyError> {
        let slot = Self::slot(&mut self.mount, side, number)?;
        if *slot == Rail::Missing {
            return Err(AssemblyError::Shortage);
        }
        *slot = if reversed {
            Rail::Reverse
        } else {
            Rail::Forward
        };
        Ok(())
    }

    /// 检查实物顺序，返回该侧离核心最近的故障。
    pub fn fault(&self, side: Side) -> Option<Fault> {
        self.mount.as_ref()?.rails[side.index()]
            .iter()
            .enumerate()
            .find_map(|(i, rail)| match rail {
                Rail::Missing => Some(Fault::Missing(i + 1)),
                Rail::Reverse => Some(Fault::Reversed(i + 1)),
                Rail::Forward => None,
            })
    }

    /// 左右装配就绪状态。不存在的出口为假，弹量、遮挡和授权另查。
    pub fn ready(&self) -> [bool; 2] {
        let Some(device) = self.device() else {
            return [false; 2];
        };
        [
            self.fault(Side::Left).is_none(),
            device == Device::Twin && self.fault(Side::Right).is_none(),
        ]
    }

    /// 新开八发演练，每个实际出口三发，余弹留箱。修理时应沿用原局。
    pub fn eight_rounds(&self) -> Result<Training, AssemblyError> {
        let device = self.device().ok_or(AssemblyError::Empty)?;
        let chest = if device == Device::Twin { 2 } else { 5 };
        let mut training = Training::new(device, 3, chest);
        self.apply_gates(&mut training, [Gate::Open; 2])?;
        Ok(training)
    }

    /// 每次确认前传入当下的场景条件。修好只解除装配禁射，不覆盖场景遮挡。
    pub fn apply_gates(
        &self,
        training: &mut Training,
        scene: [Gate; 2],
    ) -> Result<(), AssemblyError> {
        if self.device().ok_or(AssemblyError::Empty)? != training.device() {
            return Err(AssemblyError::WrongDevice);
        }
        let ready = self.ready();
        for side in [Side::Left, Side::Right] {
            let i = side.index();
            training.set_gate(side, if ready[i] { scene[i] } else { Gate::Forbidden });
        }
        Ok(())
    }
}

/// 单发按钮。断线时调用方可保持按下状态直到明确松开。
#[derive(Debug, Default)]
pub struct Trigger(bool);

impl Trigger {
    /// 只有从松开到按下的这一拍产生新触发。
    pub fn press(&mut self, down: bool) -> bool {
        let new_press = down && !self.0;
        self.0 = down;
        new_press
    }
}
