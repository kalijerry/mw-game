//! 实验室终端的外接部件：定向诱变舱、模板刻录台、培育槽各是一块贴着终端摆的方块。
//! 站点按周期向宿主读六个邻格，缺哪台就用不了哪一类命令。
use mw_runtime::sites::world_link::{Outbox, WorldRequest};

/// 宿主要认得的部件方块，顺序即 [`Parts`] 的位序。
pub const PART_BLOCKS: [&str; 3] = [
    "base:mutagen_chamber_t4",
    "base:template_writer_t4",
    "base:growth_vat_t5",
];
/// 多久看一次邻格，游戏毫秒。
pub const PART_SCAN_MS: u64 = 5_000;

const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一种部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 定向诱变舱。
    Chamber,
    /// 模板刻录台。
    Writer,
    /// 培育槽。
    Vat,
}

#[derive(Clone, Default)]
pub(super) struct Parts {
    out: Outbox,
    seen: u8,
    next_at: u64,
}

impl Parts {
    pub(super) fn has(&self, part: Part) -> bool {
        self.seen & (1 << part as u8) != 0
    }
    pub(super) fn require(&self, part: Part) -> Result<(), String> {
        let name = match part {
            Part::Chamber => "定向诱变舱",
            Part::Writer => "模板刻录台",
            Part::Vat => "培育槽",
        };
        self.has(part)
            .then_some(())
            .ok_or_else(|| format!("终端旁没有{name}"))
    }
    /// 到点且上一次已答完时，排一次邻格读取。
    pub(super) fn look(&mut self, now: u64) {
        if now >= self.next_at && self.out.pending().is_empty() {
            // 请求箱最多挂一条，一定排得进。
            let _ = self.out.read(AROUND.to_vec());
        }
    }
    /// 下一次从答复时刻起算，没人答时状态与推进步长无关。
    pub(super) fn answer(&mut self, now: u64, args: &[&str]) -> Result<(), String> {
        let (_, names) = self.out.take_read(args)?;
        self.seen = PART_BLOCKS
            .iter()
            .enumerate()
            .filter(|(_, block)| names.iter().any(|n| n == *block))
            .fold(0, |mask, (i, _)| mask | 1 << i);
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
        out.push(self.seen);
        out.extend(self.next_at.to_le_bytes());
        self.out.encode_into(out);
    }
    pub(super) fn decode_from(bytes: &mut &[u8]) -> Result<Self, String> {
        let short = || "部件记录过短".to_owned();
        let (&seen, rest) = bytes.split_first().ok_or_else(short)?;
        let (at, rest) = rest.split_first_chunk::<8>().ok_or_else(short)?;
        *bytes = rest;
        Ok(Self {
            out: Outbox::decode_from(bytes)?,
            seen,
            next_at: u64::from_le_bytes(*at),
        })
    }
}
