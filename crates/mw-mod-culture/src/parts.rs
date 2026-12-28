//! 实验室终端的外接部件：每种实验室方块对应终端里的一步。部件贴着终端摆，
//! 或贴着另一台贴终端的部件摆（终端只有六个面，九种部件摆不下一圈）。
//! 站点按周期向宿主读周围两格内的方块，缺哪台就用不了哪一步。
use mw_runtime::sites::world_link::{Outbox, WorldRequest};

/// 宿主要认得的部件方块，顺序即 [`Parts`] 的位序，与 [`Part`] 一一对应。
pub const PART_BLOCKS: [&str; 9] = [
    "base:mutagen_chamber_t4",
    "base:template_writer_t4",
    "base:growth_vat_t5",
    "base:sampler_t2",
    "base:injector_t2",
    "base:acclimator_t3",
    "base:incubator_t2",
    "base:ferment_vat",
    "base:culture_vat_t3",
];
/// 多久看一次周围，游戏毫秒。
pub const PART_SCAN_MS: u64 = 5_000;

/// 离终端一步的六格在前，两步的十八格在后。
const AROUND: [[i32; 3]; 24] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
    [2, 0, 0],
    [-2, 0, 0],
    [0, 2, 0],
    [0, -2, 0],
    [0, 0, 2],
    [0, 0, -2],
    [1, 1, 0],
    [1, -1, 0],
    [-1, 1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [1, 0, -1],
    [-1, 0, 1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, 1, -1],
    [0, -1, 1],
    [0, -1, -1],
];
const NEAR: usize = 6;

/// 一种部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 定向诱变舱。
    Chamber,
    /// 模板刻录台。
    Writer,
    /// 培育槽。
    Vat,
    /// 取样台。
    Sampler,
    /// 注入台。
    Injector,
    /// 驯化舱。
    Acclimator,
    /// 培养箱。
    Incubator,
    /// 发酵缸：能接种，批次慢。
    Ferment,
    /// 培养罐：能接种，全速。
    Culture,
}

impl Part {
    /// 全部部件，按 [`PART_BLOCKS`] 的顺序。
    pub const ALL: [Self; 9] = [
        Self::Chamber,
        Self::Writer,
        Self::Vat,
        Self::Sampler,
        Self::Injector,
        Self::Acclimator,
        Self::Incubator,
        Self::Ferment,
        Self::Culture,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Chamber => "定向诱变舱",
            Self::Writer => "模板刻录台",
            Self::Vat => "培育槽",
            Self::Sampler => "取样台",
            Self::Injector => "注入台",
            Self::Acclimator => "驯化舱",
            Self::Incubator => "培养箱",
            Self::Ferment => "发酵缸",
            Self::Culture => "培养罐",
        }
    }
}

/// 读到的方块里哪些部件算接上了：离得远的要靠着一台贴终端的部件。
fn attached(names: &[&str]) -> u16 {
    let bit = |name: &str| PART_BLOCKS.iter().position(|b| *b == name);
    let touching = |a: [i32; 3], b: [i32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<i32>() == 1;
    let near: Vec<[i32; 3]> = (0..NEAR)
        .filter(|&i| names.get(i).is_some_and(|n| bit(n).is_some()))
        .map(|i| AROUND[i])
        .collect();
    names
        .iter()
        .zip(AROUND)
        .enumerate()
        .filter(|(i, (_, at))| *i < NEAR || near.iter().any(|&n| touching(n, *at)))
        .filter_map(|(_, (name, _))| bit(name))
        .fold(0, |mask, i| mask | 1 << i)
}

#[derive(Clone, Default)]
pub(super) struct Parts {
    out: Outbox,
    seen: u16,
    next_at: u64,
}

impl Parts {
    pub(super) fn has(&self, part: Part) -> bool {
        self.seen & (1 << part as u8) != 0
    }
    pub(super) fn require(&self, part: Part) -> Result<(), String> {
        self.has(part)
            .then_some(())
            .ok_or_else(|| format!("终端旁没有{}", part.label()))
    }
    /// 有没有能接种的缸。
    pub(super) fn has_vat(&self) -> bool {
        self.has(Part::Ferment) || self.has(Part::Culture)
    }
    pub(super) fn require_vat(&self) -> Result<(), String> {
        self.has_vat()
            .then_some(())
            .ok_or_else(|| "终端旁没有发酵缸或培养罐".into())
    }
    /// 到点且上一次已答完时，排一次周围读取。
    pub(super) fn look(&mut self, now: u64) {
        if now >= self.next_at && self.out.pending().is_empty() {
            // 请求箱最多挂一条，一定排得进。
            let _ = self.out.read(AROUND.to_vec());
        }
    }
    /// 下一次从答复时刻起算，没人答时状态与推进步长无关。
    pub(super) fn answer(&mut self, now: u64, args: &[&str]) -> Result<(), String> {
        let (_, names) = self.out.take_read(args)?;
        let names: Vec<&str> = names.iter().map(|n| n.as_ref()).collect();
        self.seen = attached(&names);
        self.next_at = now + PART_SCAN_MS;
        Ok(())
    }
    pub(super) fn due_in(&self, now: u64) -> Option<u64> {
        self.out
            .pending()
            .is_empty()
            .then(|| self.next_at.saturating_sub(now).max(1))
    }
    pub(super) fn requests(&self) -> Vec<WorldRequest> {
        self.out.pending().to_vec()
    }
    pub(super) fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend(self.seen.to_le_bytes());
        out.extend(self.next_at.to_le_bytes());
        self.out.encode_into(out);
    }
    pub(super) fn decode_from(bytes: &mut &[u8]) -> Result<Self, String> {
        let short = || "部件记录过短".to_owned();
        let (seen, rest) = bytes.split_first_chunk::<2>().ok_or_else(short)?;
        let (at, rest) = rest.split_first_chunk::<8>().ok_or_else(short)?;
        *bytes = rest;
        Ok(Self {
            out: Outbox::decode_from(bytes)?,
            seen: u16::from_le_bytes(*seen),
            next_at: u64::from_le_bytes(*at),
        })
    }
}
