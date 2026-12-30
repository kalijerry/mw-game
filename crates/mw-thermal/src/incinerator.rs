//! Run-length encoded FIFO. Solids reserve an ash slot before the first
//! fraction of each ten-item group, liquid waste never occupies that slot.
use crate::codec::{Dec, DecodeError, Enc};
use crate::{bounded, InsertError, Mu, Units};
use std::collections::VecDeque;

const WASTE: [(&str, u64); 5] = [
    ("sawdust", 50_000),
    ("straw", 80_000),
    ("tar_residue", 300_000),
    ("plastic_scrap", 600_000),
    ("waste_solvent", 2_000),
];
const SOLVENT: usize = 4;

/// 焚烧炉运行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncineratorState {
    /// 正在消耗废料发电。
    Running,
    /// 无废料可烧或负载为 0。
    Idle,
    /// 队首为固体废料且缺少可用灰渣槽位，已停机。
    AshFull,
}
/// 焚烧炉单次推进的输出结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncinOut {
    /// 本步产生的电能，单位毫单位。
    pub energy_mu: Mu,
    /// 本步满 10 件固体废料后排出的灰渣数。
    pub ash_out: u64,
    /// 本步完全燃尽的固体废料件数。
    pub solids_burnt: u64,
    /// 推进结束时的运行状态。
    pub state: IncineratorState,
}

/// 采用游程编码先进先出队列的废料焚烧炉。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incinerator {
    large: bool,
    capacity: u64,
    stock: u64,
    runs: VecDeque<(usize, u64)>,
    progress_mu: u64,
    ash_count: u8,
    reserved: bool,
}

impl Default for Incinerator {
    fn default() -> Self {
        Self::new(false)
    }
}
impl Incinerator {
    /// 新建无容量上限的焚烧炉（`large` 为 `true` 时为大型，否则小型）。
    pub fn new(large: bool) -> Self {
        Self::with_capacity(large, u64::MAX)
    }
    /// 按给定总废料容量上限新建焚烧炉。
    pub fn with_capacity(large: bool, capacity: u64) -> Self {
        Self {
            large,
            capacity,
            stock: 0,
            runs: VecDeque::new(),
            progress_mu: 0,
            ash_count: 0,
            reserved: false,
        }
    }
    /// 当前未满 10 件、尚未成批排出的已燃固体计数（0 至 9）。
    pub fn ash_count(&self) -> u8 {
        self.ash_count
    }
    /// 当前是否已为未完成的一组固体废料预留灰渣槽位。
    pub fn ash_reserved(&self) -> bool {
        self.reserved
    }
    /// 队列中尚未燃尽的废料总数。
    pub fn stock(&self) -> u64 {
        self.stock
    }
    fn value(&self, key: usize) -> u64 {
        WASTE[key].1 * if self.large { 55 } else { 40 } / 100
    }
    /// 向队尾压入至多 `n` 单位指定废料（可带 `base:` 前缀），返回实际接收量。
    pub fn accept(&mut self, id: &str, n: u64) -> Result<u64, InsertError> {
        let key = WASTE
            .iter()
            .position(|x| x.0 == id.strip_prefix("base:").unwrap_or(id))
            .ok_or(InsertError::NotFuel)?;
        let n = n.min(self.capacity - self.stock);
        if n == 0 {
            return Ok(0);
        }
        if let Some((_, count)) = self.runs.back_mut().filter(|x| x.0 == key) {
            *count += n
        } else {
            self.runs.push_back((key, n))
        }
        self.stock += n;
        Ok(n)
    }

    /// ash_room includes a slot already reserved for unfinished solids.
    pub fn advance(&mut self, dt_ms: u64, load: Units, ash_room: u64) -> IncinOut {
        let mut out = IncinOut {
            energy_mu: 0,
            ash_out: 0,
            solids_burnt: 0,
            state: IncineratorState::Idle,
        };
        let budget = load
            .min(if self.large { 270 } else { 30 })
            .saturating_mul(dt_ms);
        while let Some(&(k, n)) = self.runs.front() {
            if load == 0 {
                break;
            }
            let solid = k != SOLVENT;
            let slots = ash_room
                .saturating_sub(out.ash_out)
                .max(u64::from(self.reserved));
            if solid && slots == 0 {
                out.state = IncineratorState::AshFull;
                break;
            }
            out.state = IncineratorState::Running;
            if out.energy_mu == budget {
                break;
            }
            let units = if solid {
                n.min(
                    slots
                        .saturating_mul(10)
                        .saturating_sub(self.ash_count.into()),
                )
            } else {
                n
            };
            let value = u128::from(self.value(k));
            let possible = u128::from(units) * value - u128::from(self.progress_mu);
            let actual = bounded(possible).min(budget - out.energy_mu);
            out.energy_mu += actual;
            let progress = u128::from(self.progress_mu) + u128::from(actual);
            let done = (progress / value) as u64;
            self.progress_mu = (progress % value) as u64;
            if solid {
                let total = u128::from(self.ash_count) + u128::from(done);
                out.ash_out += (total / 10) as u64;
                self.ash_count = (total % 10) as u8;
                self.reserved = self.ash_count != 0 || self.progress_mu != 0;
                out.solids_burnt += done;
            }
            self.stock -= done;
            if done == n {
                self.runs.pop_front();
            } else {
                self.runs[0].1 -= done
            }
            if self.runs.is_empty() {
                out.state = IncineratorState::Idle
            }
        }
        out
    }

    /// 将焚烧炉状态及游程队列编码为带版本与类型标签的字节序列。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(4);
        e.byte(self.large as u8);
        e.word(self.capacity);
        e.word(self.progress_mu);
        e.byte(self.ash_count);
        e.byte(self.reserved as u8);
        e.word(self.runs.len() as u64);
        for &(key, n) in &self.runs {
            e.byte(key as u8);
            e.word(n)
        }
        e.finish()
    }
    /// 从字节序列解码并校验焚烧炉状态。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(b, 4)?;
        let mut s = Self::with_capacity(d.flag()?, d.word()?);
        s.progress_mu = d.word()?;
        s.ash_count = d.byte()?;
        s.reserved = d.flag()?;
        for _ in 0..d.word()? {
            let k = d.byte()? as usize;
            let n = d.word()?;
            if k >= WASTE.len()
                || n == 0
                || s.stock.checked_add(n).is_none()
                || s.accept(WASTE[k].0, n) != Ok(n)
            {
                return Err(DecodeError::Invalid);
            }
        }
        d.finish()?;
        let front = s.runs.front();
        let partial = front.is_some_and(|v| v.0 != SOLVENT) && s.progress_mu != 0;
        if s.ash_count >= 10
            || s.reserved != (partial || s.ash_count > 0)
            || s.progress_mu >= front.map_or(1, |v| s.value(v.0))
        {
            return Err(DecodeError::Invalid);
        }
        Ok(s)
    }
}
