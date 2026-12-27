//! 约束烧结：场里定取向，烧结，查缺陷，不行就回压一次。

/// 核的取向，下游设备各认一种。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aim {
    /// 储能向：催化炉、图鉴、熔星炉认的普通致密核。
    #[default]
    Storage,
    /// 承重向：批量钻机认。
    Bearing,
    /// 导热向：并行熔炉认。
    Thermal,
}

impl Aim {
    /// 三种取向，存档和按钮按这个次序记。
    pub const ALL: [Self; 3] = [Self::Storage, Self::Bearing, Self::Thermal];
}

/// 自带的铜线圈烧一次要几秒。
const COPPER_SECS: u32 = 240;
/// 有够冷的超导磁体时要几秒。
const FIELD_SECS: u32 = 120;
/// 换一种取向，重新调场要几秒。
const REALIGN_SECS: u32 = 120;
/// 回压一次要几秒。
pub const REPRESS_SECS: u32 = 90;
/// 冷却水至少分到这么多千分比才开烧。
const MIN_COLD: u64 = 500;
/// 缺陷不超过这么多直接出核。
const PASS: u32 = 15;
/// 缺陷不超过这么多还能回压救回来。
const FIXABLE: u32 = 40;

/// 烧结炉周围的条件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SinterRig {
    /// 冷却水分到的千分比。
    pub cold: u64,
    /// 贴着的超导磁体够不够冷。
    pub field: bool,
    /// 附近有几台会让场变歪的磁敏设备。
    pub sensitive: u32,
    /// 炉边有几块电磁屏蔽板；一块顶一台。
    pub shields: u32,
    /// 上一次供电够不够。
    pub powered: bool,
}

/// 查缺陷的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 直接出核。
    Pass,
    /// 回压一次再出核。
    Repress,
    /// 散回粉。
    Scrap,
}

impl SinterRig {
    /// 冷却水够不够开烧。
    pub const fn cooled(&self) -> bool {
        self.cold >= MIN_COLD
    }

    /// 照眼下的条件烧出来有多少缺陷。
    pub fn defects(&self) -> u32 {
        let short = 1_000 - self.cold.min(1_000);
        let warm = u32::try_from(short / 25).unwrap_or(u32::MAX);
        let coil = if self.field { 0 } else { 10 };
        warm + coil + self.sensitive.saturating_sub(self.shields) * 12
    }

    /// 查出来会怎么判。
    pub fn verdict(&self) -> Verdict {
        match self.defects() {
            0..=PASS => Verdict::Pass,
            n if n <= FIXABLE => Verdict::Repress,
            _ => Verdict::Scrap,
        }
    }

    /// 烧一次要几秒，不含调场和回压。
    pub const fn secs(&self) -> u32 {
        match self.field {
            true => FIELD_SECS,
            false => COPPER_SECS,
        }
    }
}

/// 烧结里发生的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinterEvent {
    /// 场调好了。
    Realigned,
    /// 有缺陷，开始回压。
    Repressing,
    /// 出了一颗核；`repressed` 是有没有回压过。
    Done {
        /// 有没有回压过。
        repressed: bool,
    },
    /// 缺陷太多，散回粉。
    Scrapped,
}

/// 正在烧的一个坯。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sinter {
    /// 原料在 [`super::MATERIALS`] 里的序号。
    pub material: u8,
    /// 往哪个取向烧。
    pub aim: Aim,
    /// 调场还差几秒。
    pub realign: u32,
    /// 烧了几份；满 [`Sinter::FULL`] 份就查缺陷。有超导场时一秒两份。
    pub baked: u32,
    /// 回压还差几秒；没在回压时是零。
    pub repress: u32,
}

impl Sinter {
    /// 烧满要多少份。
    pub const FULL: u32 = COPPER_SECS;

    /// 开烧一个坯；`last` 是炉子上一次的取向，不一样要先调场。
    pub fn new(material: u8, aim: Aim, last: Option<Aim>) -> Self {
        let same = last.is_none_or(|l| l == aim);
        Self {
            material,
            aim,
            realign: if same { 0 } else { REALIGN_SECS },
            baked: 0,
            repress: 0,
        }
    }

    /// 照眼下的条件还差几秒查完缺陷，回压中的算到回压完。
    pub fn left(&self, rig: &SinterRig) -> u32 {
        if self.repress > 0 {
            return self.repress;
        }
        let rate = Self::FULL / rig.secs();
        self.realign + (Self::FULL - self.baked).div_ceil(rate)
    }

    /// 走一整秒。没电或冷却不够就原地等着。
    pub fn second(&mut self, rig: &SinterRig) -> Option<SinterEvent> {
        if !rig.powered || !rig.cooled() {
            return None;
        }
        if self.realign > 0 {
            self.realign -= 1;
            return (self.realign == 0).then_some(SinterEvent::Realigned);
        }
        if self.repress > 0 {
            self.repress -= 1;
            return (self.repress == 0).then_some(SinterEvent::Done { repressed: true });
        }
        self.baked = (self.baked + Self::FULL / rig.secs()).min(Self::FULL);
        if self.baked < Self::FULL {
            return None;
        }
        Some(match rig.verdict() {
            Verdict::Pass => SinterEvent::Done { repressed: false },
            Verdict::Scrap => SinterEvent::Scrapped,
            Verdict::Repress => {
                self.repress = REPRESS_SECS;
                SinterEvent::Repressing
            }
        })
    }
}
