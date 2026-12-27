//! 分级压制：预压装套，再一级一级加压，级间去应力。

/// 压得快还是慢。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// 三级慢压，每级攒的应力小。
    #[default]
    Slow,
    /// 两级快压，每级攒的应力大。
    Fast,
}

impl Pace {
    /// 两种快慢，存档和按钮按这个次序记。
    pub const ALL: [Self; 2] = [Self::Slow, Self::Fast];

    /// 分几级。
    pub const fn stages(self) -> u8 {
        match self {
            Self::Slow => 3,
            Self::Fast => 2,
        }
    }

    const fn secs(self) -> u32 {
        match self {
            Self::Slow => 60,
            Self::Fast => 45,
        }
    }

    const fn stress(self) -> u32 {
        match self {
            Self::Slow => 40,
            Self::Fast => 75,
        }
    }
}

/// 预压和装粉套要几秒。
const LOAD_SECS: u32 = 30;
/// 一座去应力炉退一次火要几秒；接两座减半。
const RELIEF_SECS: u32 = 40;
/// 退一次火放掉多少应力。
const RELIEF: u32 = 20;
/// 普通粉里有氧化物和粗粒，每级多攒这么多应力。
const COARSE_STRESS: u32 = 5;
/// 坯子能扛的应力。
const LIMIT: u32 = 100;
/// 有约束场时能多扛这么多。
const FIELD_LIMIT: u32 = 40;

/// 压机周围的条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PressRig {
    /// 贴着几座去应力炉。
    pub ovens: u32,
    /// 贴着的超导磁体够不够冷；够冷才有约束场。
    pub field: bool,
    /// 上一次供电够不够。
    pub powered: bool,
}

impl PressRig {
    /// 坯子能扛的应力上限。
    pub const fn limit(&self) -> u32 {
        match self.field {
            true => LIMIT + FIELD_LIMIT,
            false => LIMIT,
        }
    }

    const fn relief_secs(&self) -> u32 {
        match self.ovens {
            0 | 1 => RELIEF_SECS,
            _ => RELIEF_SECS / 2,
        }
    }
}

/// 照眼下的条件压一个坯会怎样。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressPlan {
    /// 一共几秒；会裂的算到裂为止。
    pub secs: u32,
    /// 应力最高到多少。
    pub peak: u32,
    /// 会在第几级裂。
    pub cracks: Option<u8>,
}

/// 压制里发生的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressEvent {
    /// 压好了一个坯。
    Pressed,
    /// 裂了，粉要收回去。
    Cracked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Load,
    Press,
    Relieve,
}

/// 正在压的一个坯。设置在开压时定下，中途改设置只影响下一个。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// 原料在 [`super::MATERIALS`] 里的序号。
    pub material: u8,
    /// 用的是不是净粉。
    pub pure: bool,
    /// 快压还是慢压。
    pub pace: Pace,
    /// 级间去不去应力。
    pub relieve: bool,
    /// 压完几级。
    pub stage: u8,
    /// 眼下的应力。
    pub stress: u32,
    /// 这一步还差几秒。
    pub left: u32,
    step: Step,
}

impl Press {
    /// 开一个坯，先预压装套。
    pub const fn new(material: u8, pure: bool, pace: Pace, relieve: bool) -> Self {
        Self {
            material,
            pure,
            pace,
            relieve,
            stage: 0,
            stress: 0,
            left: LOAD_SECS,
            step: Step::Load,
        }
    }

    /// 现在是不是在去应力。
    pub fn relieving(&self) -> bool {
        self.step == Step::Relieve
    }

    /// 走一整秒。没电或去应力炉拆了就原地等着，压到一半的不丢。
    pub fn second(&mut self, rig: &PressRig) -> Option<PressEvent> {
        if !rig.powered || (self.relieving() && rig.ovens == 0) {
            return None;
        }
        self.left = self.left.saturating_sub(1);
        if self.left > 0 {
            return None;
        }
        match self.step {
            Step::Load => self.next_stage(),
            Step::Relieve => {
                self.stress = self.stress.saturating_sub(RELIEF);
                self.next_stage();
            }
            Step::Press => {
                let coarse = if self.pure { 0 } else { COARSE_STRESS };
                self.stress += self.pace.stress() + coarse;
                self.stage += 1;
                if self.stress > rig.limit() {
                    return Some(PressEvent::Cracked);
                }
                if self.stage == self.pace.stages() {
                    return Some(PressEvent::Pressed);
                }
                if self.relieve {
                    (self.step, self.left) = (Step::Relieve, rig.relief_secs());
                } else {
                    self.next_stage();
                }
            }
        }
        None
    }

    fn next_stage(&mut self) {
        (self.step, self.left) = (Step::Press, self.pace.secs());
    }

    /// 一直照 `rig` 压下去会怎样，供开压前预告。去应力但没接炉子时没有。
    pub fn plan(mut self, rig: &PressRig) -> Option<PressPlan> {
        if self.relieve && rig.ovens == 0 {
            return None;
        }
        let rig = PressRig {
            powered: true,
            ..*rig
        };
        let mut plan = PressPlan {
            secs: 0,
            peak: self.stress,
            cracks: None,
        };
        loop {
            // 一步一步跳，不逐秒数。
            plan.secs += self.left;
            self.left = 1;
            let event = self.second(&rig);
            plan.peak = plan.peak.max(self.stress);
            if let Some(event) = event {
                plan.cracks = (event == PressEvent::Cracked).then_some(self.stage);
                return Some(plan);
            }
        }
    }

    /// 存档用的一步：装套、加压、去应力依次是 0、1、2。
    pub const fn step_code(&self) -> u8 {
        self.step as u8
    }

    /// 读回 [`Self::step_code`]；认不出时返回假，状态不动。
    pub fn set_step_code(&mut self, code: u8) -> bool {
        let steps = [Step::Load, Step::Press, Step::Relieve];
        let Some(&step) = steps.get(usize::from(code)) else {
            return false;
        };
        self.step = step;
        true
    }
}
