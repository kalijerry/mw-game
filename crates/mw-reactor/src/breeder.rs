//! 贮存场的可选发电小游戏。每批用四格盐，处理机收回两格燃料盐和一格增殖盐。
//! 所有时长和产量仅用于游戏平衡。每拍 100 毫秒，与贮存场同步。
use crate::codec::{Dec, DecodeError, Enc};
use crate::power_fission_core_later::{decay_output, DecayPellet};

const TAG: u8 = 31;
const BATCH: u64 = 600;
const PELLET: DecayPellet = DecayPellet {
    initial: 24,
    half_life_ms: 30000,
};
const EMPTY: u64 = 1200;

/// 一台处理机与一座余热电池并行。产物未交付完不会再投同类原料。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cycle {
    tier: u8,
    progress: u64,
    returned: u8,
    breeder: u8,
    waste: bool,
    paused: bool,
    pellet_ticks: u64,
    due: [u8; 4],
}

/// 本拍可用的升级和出货状况。
#[derive(Clone, Copy, Default)]
pub struct Controls {
    /// 加速器档位，零为不装。
    pub drive: u8,
    /// 已装调节器。
    pub regulate: bool,
    /// 出口尚未取走的芯块数。
    pub stock: u32,
    /// 处理机已安装。
    pub process: bool,
}

impl Cycle {
    /// 启动下一批需要补多少份盐。回收的增殖盐在下批启动时才转为燃料。
    pub fn salt_needed(&self) -> Option<u8> {
        (self.tier == 0 && !self.waste && !self.paused && self.due[..3] == [0; 3])
            .then_some(4 - self.returned - self.breeder)
    }
    /// 只有原料确实齐全时才调用。高档源棒每批能多回收芯块。
    pub fn load(&mut self, tier: u8) -> bool {
        if self.salt_needed().is_none() || !(1..=3).contains(&tier) {
            return false;
        }
        self.returned = 0;
        self.breeder = 0;
        self.tier = tier;
        true
    }
    /// 电池是否可以装入下一块。
    pub fn accepts_pellet(&self) -> bool {
        self.pellet_ticks == 0 && self.due[3] == 0
    }
    /// 装入一枚芯块。
    pub fn insert_pellet(&mut self) -> bool {
        if !self.accepts_pellet() {
            return false;
        }
        self.pellet_ticks = 1;
        true
    }
    /// 按出口余量控制下批进料，四块停、一块续。
    pub fn regulate(&mut self, c: Controls) {
        self.paused = c.regulate && (c.stock >= 4 || self.paused && c.stock > 1);
    }
    /// 推进整拍。出料堵塞只影响下一批，余热支路可以继续运行。
    pub fn tick(&mut self, c: Controls) {
        if self.tier > 0 {
            self.progress += 1 + u64::from(c.drive.min(3));
            if self.progress >= BATCH {
                self.progress = 0;
                self.due[0] = 1;
                self.due[1] = 1;
                self.due[2] = self.tier;
                self.tier = 0;
                self.waste = true;
            }
        }
        if self.waste && c.process {
            self.returned = 2;
            self.breeder = 1;
            self.waste = false;
        }
        if self.pellet_ticks != 0 {
            self.pellet_ticks += 1;
            if self.pellet_ticks > EMPTY {
                self.due[3] = 1;
                self.pellet_ticks = 0;
            }
        }
    }
    /// 源棒电力优先供应加速器。电池独立按整段衰减。
    pub fn power(&self, drive: u8) -> u64 {
        let main = if self.tier > 0 {
            120 - 30 * u64::from(drive.min(3))
        } else {
            0
        };
        let extra = if self.pellet_ticks == 0 {
            0
        } else {
            decay_output(PELLET.strength_at((self.pellet_ticks - 1) * 100), 1000)
        };
        main + extra
    }
    /// 待交付的衰竭源棒、乏燃料棒、芯块、失效芯块。
    pub fn due(&self) -> [u8; 4] {
        self.due
    }
    /// 只结算已进入出料口的件数。
    pub fn deliver(&mut self, slot: usize, count: u8) -> bool {
        let Some(n) = self.due.get_mut(slot) else {
            return false;
        };
        if *n < count {
            return false;
        }
        *n -= count;
        true
    }
    /// 等待处理机、调节器放行或出料。
    pub fn blocked(&self) -> bool {
        self.waste || self.paused || self.due != [0; 4]
    }
    /// 保存进度与两种回收盐，不重复计算已经交付的货。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(TAG);
        e.byte(self.tier);
        e.word(self.progress);
        e.byte(self.returned);
        e.byte(self.breeder);
        e.byte(self.waste.into());
        e.byte(self.paused.into());
        e.word(self.pellet_ticks);
        for n in self.due {
            e.byte(n)
        }
        e.finish()
    }
    /// 校验存档中的在制、余热及出货数量。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, TAG)?;
        let s = Self {
            tier: d.byte()?,
            progress: d.word()?,
            returned: d.byte()?,
            breeder: d.byte()?,
            waste: d.flag()?,
            paused: d.flag()?,
            pellet_ticks: d.word()?,
            due: [d.byte()?, d.byte()?, d.byte()?, d.byte()?],
        };
        d.finish()?;
        if s.tier > 3
            || s.progress >= BATCH
            || s.tier == 0 && s.progress != 0
            || !matches!((s.returned, s.breeder), (0, 0) | (2, 1))
            || s.waste && s.returned != 0
            || s.tier > 0 && (s.waste || s.returned != 0 || s.due[..3] != [0; 3])
            || s.pellet_ticks > EMPTY
            || s.pellet_ticks != 0 && s.due[3] != 0
            || s.due[0] > 1
            || s.due[1] > 1
            || s.due[2] > 3
            || s.due[3] > 1
        {
            return Err(DecodeError::Invalid);
        }
        Ok(s)
    }
}
