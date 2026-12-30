//! 封印区生产试炼。窗口左开右闭，解封后只把后续交付计入供奉。
use crate::codec::Reader;
use std::collections::VecDeque;

/// 六个封印区的默认试炼名称与窗口内规定交付数量。
pub const ZONES: [(&str, u32); 6] = [
    ("钢板", 60),
    ("电机", 40),
    ("控制板", 30),
    ("驱动模块", 20),
    ("传感阵列", 12),
    ("小型处理器", 8),
];

/// 封印区试炼的窗口时长与规定数量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trial {
    /// 滑窗时长，单位为游戏毫秒。
    pub window_ms: u64,
    /// 解封所需的窗口内累计交付数量。
    pub need: u32,
}
impl Trial {
    /// 按区编号（1 至 6）获取默认试炼配置（300 秒窗口）；越界返回 `None`。
    pub fn for_zone(zone: u8) -> Option<Self> {
        let (_, need) = *ZONES.get(usize::from(zone.checked_sub(1)?))?;
        Some(Self {
            window_ms: 300000,
            need,
        })
    }
}

/// 单次交付后的试炼进度快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrialProgress {
    /// 当前滑窗内累计的交付数量。
    pub in_window: u32,
    /// 解封尚需的数量；已解封时为 0。
    pub remaining: u32,
    /// 该封印区是否已解封。
    pub unlocked: bool,
}

/// 封印区试炼滑窗、解封时刻与后续供奉累计状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrialState {
    trial: Option<Trial>,
    latest: u64,
    deliveries: VecDeque<(u64, u64)>,
    total: u64,
    unlocked_at: Option<u64>,
    offered: u64,
}

impl TrialState {
    /// 返回解封时刻（游戏毫秒）；尚未解封时返回 `None`。
    pub fn unlocked_at(&self) -> Option<u64> {
        self.unlocked_at
    }
    /// 返回供奉累计可兑换的特产精炼品份数（每两倍目标数兑换 1 份）。
    pub fn refined(&self) -> u64 {
        self.trial
            .map_or(0, |t| self.offered / (2 * u64::from(t.need)))
    }

    fn progress(&self, t: &Trial) -> TrialProgress {
        let in_window = u32::try_from(self.total).unwrap_or(u32::MAX);
        let unlocked = self.unlocked_at.is_some();
        let remaining = if unlocked {
            0
        } else {
            t.need.saturating_sub(in_window)
        };
        TrialProgress {
            in_window,
            remaining,
            unlocked,
        }
    }

    /// 无效配置或时间倒退不会消耗交付。需区分错误时用 `TrialState::try_deliver`。
    pub fn deliver(&mut self, t: &Trial, at_ms: u64, count: u32) -> TrialProgress {
        self.try_deliver(t, at_ms, count)
            .unwrap_or_else(|_| self.progress(self.trial.as_ref().unwrap_or(t)))
    }

    /// 按时刻记录交付并推进滑窗与解封状态；配置无效、时间倒退或溢出时返回错误且不改状态。
    pub fn try_deliver(
        &mut self,
        t: &Trial,
        at_ms: u64,
        count: u32,
    ) -> Result<TrialProgress, &'static str> {
        if t.window_ms == 0 || t.need == 0 || self.trial.is_some_and(|c| c != *t) {
            return Err("试炼配置无效或已变更");
        }
        if at_ms < self.latest {
            return Err("交付时间倒退");
        }
        let count = u64::from(count);
        if self.total.checked_add(count).is_none() || self.offered.checked_add(count).is_none() {
            return Err("交付数量溢出");
        }
        self.trial = Some(*t);
        self.latest = at_ms;
        while let Some(&(at, n)) = self.deliveries.front() {
            if at_ms - at < t.window_ms {
                break;
            }
            self.total -= n;
            self.deliveries.pop_front();
        }
        if count > 0 {
            if let Some((_, n)) = self.deliveries.back_mut().filter(|(at, _)| *at == at_ms) {
                *n += count;
            } else {
                self.deliveries.push_back((at_ms, count));
            }
            self.total += count;
            if self.unlocked_at.is_some() {
                self.offered += count;
            } else if self.total >= u64::from(t.need) {
                self.unlocked_at = Some(at_ms);
            }
        }
        Ok(self.progress(t))
    }

    /// 将试炼状态编码为版本 1 的小端字节串。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.trial.is_some() as u8];
        if let Some(t) = self.trial {
            b.extend(t.window_ms.to_le_bytes());
            b.extend(t.need.to_le_bytes());
            b.extend(self.latest.to_le_bytes());
            b.push(self.unlocked_at.is_some() as u8);
            if let Some(at) = self.unlocked_at {
                b.extend(at.to_le_bytes());
            }
            b.extend(self.offered.to_le_bytes());
            b.extend((self.deliveries.len() as u64).to_le_bytes());
            for (at, n) in &self.deliveries {
                b.extend(at.to_le_bytes());
                b.extend(n.to_le_bytes());
            }
        }
        b
    }

    /// 从版本 1 小端字节串解码试炼状态并校验滑窗与解封不变量。
    pub fn decode(b: &[u8]) -> Result<Self, &'static str> {
        let mut r = Reader::new(b)?;
        if !r.flag()? {
            r.end()?;
            return Ok(Self::default());
        }
        let t = Trial {
            window_ms: r.u64()?,
            need: r.u32()?,
        };
        let latest = r.u64()?;
        let unlocked_at = if r.flag()? { Some(r.u64()?) } else { None };
        let offered = r.u64()?;
        if t.window_ms == 0
            || t.need == 0
            || unlocked_at.is_some_and(|a| a > latest)
            || (unlocked_at.is_none() && offered != 0)
        {
            return Err("试炼状态无效");
        }
        let mut total = 0u64;
        let mut deliveries = VecDeque::new();
        for _ in 0..r.u64()? {
            let (at, n) = (r.u64()?, r.u64()?);
            if n == 0
                || at > latest
                || latest - at >= t.window_ms
                || deliveries.back().is_some_and(|&(time, _)| time >= at)
            {
                return Err("交付记录无效");
            }
            total = total.checked_add(n).ok_or("交付总数溢出")?;
            deliveries.push_back((at, n));
        }
        r.end()?;
        if unlocked_at.is_none() && total >= u64::from(t.need) {
            return Err("已达标但未解封");
        }
        Ok(Self {
            trial: Some(t),
            latest,
            deliveries,
            total,
            unlocked_at,
            offered,
        })
    }
}

/// 按交付量与目标数计算供奉兑换份数（每 `2 * need` 兑换 1 份）；`need` 为 0 时返回 0。
pub fn offering_yield(delivered: u32, need: u32) -> u32 {
    u64::from(delivered)
        .checked_div(2 * u64::from(need))
        .unwrap_or(0) as u32
}
