//! 环的装配：扇区件上环、吊装、单独试。每个方位一个工位，最多同时开三个。
//!
//! 供能段和控制段要等本方位的承力段试过才能上。吊装要本方位有吊机，单独试要有冷源车。
//! 整段预装件出厂前试过，吊完就算过。
//! 吊到一半断供超时，只有那一件走样退下来；试到一半断供超时从头再试。

use super::commission::Commission;
use super::rail::{quarters, staff, TRAVEL_MS};
use super::sector::{side_of, Grade, Sector, SectorKind, SECTOR_COUNT};
use super::{Aids, Side};

/// 最多同时开几个扇区。
pub const MAX_OPEN: usize = 3;
/// 吊一件要多久，毫秒。
pub const HOIST_MS: u64 = 30_000;
/// 单独试一件要多久，毫秒。
pub const CHECK_MS: u64 = 20_000;

/// 一个正在装的扇区。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Berth {
    /// 所在的环位，`0..SECTOR_COUNT`。
    pub pos: u8,
    /// 吊完了，在单独试。
    pub testing: bool,
    /// 整段预装件：吊完直接算过。
    pub prebuilt: bool,
    /// 手上的吊机（在试时是冷源车）原来摆在哪个方位；`None` 是还没派到。
    pub tool: Option<Side>,
    /// 这一步的工装从几个四分之一圈外开来。
    pub away: u8,
    /// 这一步已走的毫秒数。
    pub at_ms: u64,
    /// 这一步累积的断供毫秒数。
    pub lapse_ms: u64,
}

impl Berth {
    /// 这一步每秒要多少电。
    pub fn power(&self) -> u64 {
        match (self.testing, SectorKind::at(self.pos)) {
            (false, _) => 500,
            (true, SectorKind::Bearing) => 400,
            (true, SectorKind::Control) => 600,
            // 供能段带载测试，先验一遍电网撑不撑得住充能的中段。
            (true, SectorKind::Power) => 1_500,
        }
    }

    /// 这一步要多久，毫秒。
    pub fn duration(&self) -> u64 {
        let work = if self.testing { CHECK_MS } else { HOIST_MS };
        work + u64::from(self.away) * TRAVEL_MS
    }

    fn next_change_ms(&self, held: bool, buffered: bool) -> Option<u64> {
        if held {
            Some(self.duration().saturating_sub(self.at_ms).max(1))
        } else if self.at_ms == 0 {
            None
        } else {
            let limit = Commission::lapse_limit(buffered);
            Some(limit.saturating_sub(self.lapse_ms).max(1))
        }
    }
}

/// 一件扇区件为什么上不了环。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refusal {
    /// 这种段的环位全占了。
    Full,
    /// 三个工位都开着，或空位所在方位正忙。
    Busy,
    /// 本方位的承力段还没试过。
    Unsupported,
    /// 和旁边扇区档位差太大，换一档的件。
    Grade,
}

/// 环上的状态，字段就是存档内容。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ring {
    /// 各环位上的件的档位；空位是 `None`。
    pub grades: [Option<Grade>; SECTOR_COUNT as usize],
    /// 试过的环位掩码。
    pub passed: u16,
    /// 四个方位的工位。
    pub berths: [Option<Berth>; 4],
}

impl Ring {
    /// 十二段是不是全试过了。
    pub fn closed(&self) -> bool {
        self.passed == (1 << SECTOR_COUNT) - 1
    }

    /// 开着的工位数。
    pub fn open(&self) -> usize {
        self.berths.iter().flatten().count()
    }

    /// 某环位上的件试过没有。
    pub fn is_passed(&self, pos: u8) -> bool {
        self.passed & (1 << pos) != 0
    }

    fn check_place(&self, pos: u8, grade: Grade) -> Result<(), Refusal> {
        if self.open() >= MAX_OPEN || self.berths[side_of(pos) as usize].is_some() {
            return Err(Refusal::Busy);
        }
        if SectorKind::at(pos) != SectorKind::Bearing && !self.is_passed(pos - pos % 3) {
            return Err(Refusal::Unsupported);
        }
        let n = SECTOR_COUNT;
        let fits = |p: u8| self.grades[usize::from(p)].is_none_or(|g| g.fits(grade));
        if !fits((pos + 1) % n) || !fits((pos + n - 1) % n) {
            return Err(Refusal::Grade);
        }
        Ok(())
    }

    /// 这件会上到哪个环位：先挑摆了吊机的方位，再按环位顺序。上不了时给最接近能上的原因。
    pub fn target(&self, sector: Sector, cranes: u8) -> Result<u8, Refusal> {
        let free = (0..SECTOR_COUNT)
            .filter(|&p| SectorKind::at(p) == sector.kind && self.grades[usize::from(p)].is_none());
        let mut why = Refusal::Full;
        let mut spare = None;
        for pos in free {
            match self.check_place(pos, sector.grade) {
                Ok(()) if cranes & side_of(pos).bit() != 0 => return Ok(pos),
                Ok(()) => spare = spare.or(Some(pos)),
                Err(e) => why = why.max(e),
            }
        }
        spare.ok_or(why)
    }

    /// 把一件扇区件放进工位。
    pub fn place(&mut self, sector: Sector, cranes: u8) -> Result<u8, Refusal> {
        let pos = self.target(sector, cranes)?;
        self.grades[usize::from(pos)] = Some(sector.grade);
        self.berths[side_of(pos) as usize] = Some(Berth {
            pos,
            prebuilt: sector.prebuilt,
            ..Berth::default()
        });
        Ok(pos)
    }

    /// 按工装摆位和轨道给各工位派吊机、冷源车。开工后换了来处不重算行程。
    pub fn staff(&mut self, aids: Aids) {
        for (testing, homes) in [(false, aids.cranes), (true, aids.chillers)] {
            let mut want = [false; 4];
            let mut holds = [None; 4];
            for (i, b) in self.berths.iter().enumerate() {
                if let Some(b) = b.filter(|b| b.testing == testing) {
                    (want[i], holds[i]) = (true, b.tool);
                }
            }
            staff(homes, aids.rail, want, &mut holds);
            for (side, b) in Side::ALL.into_iter().zip(&mut self.berths) {
                let Some(b) = b.as_mut().filter(|b| b.testing == testing) else {
                    continue;
                };
                b.tool = holds[side as usize];
                if b.at_ms == 0 {
                    b.away = b.tool.map_or(0, |from| quarters(from, side));
                }
            }
        }
    }

    /// 缺吊机或冷源车的第一个工位：`(方位, 在试)`。
    pub fn missing_aid(&self) -> Option<(Side, bool)> {
        Side::ALL.into_iter().find_map(|side| {
            let b = self.berths[side as usize]?;
            b.tool.is_none().then_some((side, b.testing))
        })
    }

    fn held(side: Side, b: &Berth, powered: bool, starved: u8) -> bool {
        powered && b.tool.is_some() && starved & side.bit() == 0
    }

    /// 某个方位的工位每秒要多少电；空着或缺工装是 0。
    pub fn side_demand(&self, side: Side) -> u64 {
        let b = self.berths[side as usize].as_ref();
        b.filter(|b| b.tool.is_some()).map_or(0, Berth::power)
    }

    /// 最早在多少毫秒后有工位换步或退步。
    pub fn next_change_ms(&self, powered: bool, buffered: bool, starved: u8) -> Option<u64> {
        let each = Side::ALL.into_iter().filter_map(|side| {
            let b = self.berths[side as usize].as_ref()?;
            let held = Self::held(side, b, powered, starved);
            b.next_change_ms(held, buffered)
        });
        each.min()
    }

    /// 各工位走过 `ms` 毫秒（不超过 [`Self::next_change_ms`]）。返回每种段走样退下来的件数。
    pub fn pass(&mut self, ms: u64, powered: bool, buffered: bool, starved: u8) -> [u8; 3] {
        let mut spoiled = [0; 3];
        for side in Side::ALL {
            let Some(mut b) = self.berths[side as usize] else {
                continue;
            };
            let held = Self::held(side, &b, powered, starved);
            let Some(change) = b.next_change_ms(held, buffered) else {
                continue;
            };
            let done = ms >= change;
            if held {
                b.lapse_ms = b.lapse_ms.saturating_sub(ms);
                b.at_ms += ms;
                if done && (b.testing || b.prebuilt) {
                    self.passed |= 1 << b.pos;
                    self.berths[side as usize] = None;
                    continue;
                }
                if done {
                    b.testing = true;
                    (b.at_ms, b.tool, b.away) = (0, None, 0);
                }
            } else {
                b.lapse_ms += ms;
                if done && !b.testing {
                    spoiled[usize::from(b.pos % 3)] += 1;
                    self.grades[usize::from(b.pos)] = None;
                    self.berths[side as usize] = None;
                    continue;
                }
                if done {
                    (b.at_ms, b.lapse_ms) = (0, 0);
                }
            }
            self.berths[side as usize] = Some(b);
        }
        spoiled
    }

    /// 核对读档内容。
    pub fn check(&self) -> Result<(), String> {
        let n = SECTOR_COUNT;
        let mut ok = self.passed >> n == 0 && self.open() <= MAX_OPEN;
        for pos in 0..n {
            let grade = self.grades[usize::from(pos)];
            let next = self.grades[usize::from((pos + 1) % n)];
            let berth = self.berths[side_of(pos) as usize].filter(|b| b.pos == pos);
            // 有件的环位要么试过、要么在工位上。
            ok &= grade.is_some() == (self.is_passed(pos) || berth.is_some());
            ok &= !(self.is_passed(pos) && berth.is_some());
            ok &= !matches!((grade, next), (Some(a), Some(b)) if !a.fits(b));
        }
        for (i, b) in self.berths.iter().enumerate() {
            let Some(b) = b else { continue };
            ok &= b.pos < n
                && side_of(b.pos) as usize == i
                && b.away <= 2
                && b.at_ms < b.duration()
                && b.lapse_ms < super::commission::LAPSE_BUFFERED_MS;
        }
        ok.then_some(()).ok_or_else(|| "跃迁门扇区状态非法".into())
    }
}
