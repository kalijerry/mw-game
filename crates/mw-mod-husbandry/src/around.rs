//! 蜂箱站点看周围的世界：气候由宿主告知，近旁方块按周期向宿主读取。
//! 读数写进场地（[`crate::Site`]），突变条件据此判定。
use mw_runtime::sites::world_link::{Outbox, WorldRequest, MAX_READ};
use std::collections::BTreeSet;

/// 突变条件会找的近旁方块；宿主只认这些名字（与 `data/bees.json` 由测试对照）。
pub const NEAR_BLOCKS: [&str; 30] = [
    "base:leaves_fruit",
    "base:crop_stick",
    "base:composter",
    "base:log_resin",
    "base:flower_red",
    "base:flower_yellow",
    "base:flower_blue",
    "base:ore_coal",
    "base:ore_iron",
    "base:ore_sulfur",
    "base:ore_quartz",
    "base:ore_copper",
    "base:ore_tin",
    "base:ore_lead",
    "base:ore_zinc",
    "base:ore_nickel",
    "base:ore_silver",
    "base:ore_gold",
    "base:ore_bauxite",
    "base:ore_chromium",
    "base:ore_tungsten",
    "base:ore_uranium",
    "base:flower_orange",
    "base:flower_green",
    "base:flower_cyan",
    "base:flower_lime",
    "base:flower_teal",
    "base:flower_azure",
    "base:flower_rose",
    "base:flower_magenta",
];

/// 查看半径，与突变条件一致。
pub const NEAR_RADIUS: i32 = 4;

/// 有蜂王时隔多少游戏毫秒重看一次。
pub const SCAN_MS: u64 = 30_000;

/// 一座蜂箱的查看进度。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Around {
    out: Outbox,
    found: BTreeSet<String>,
    next_at: u64,
}

fn offsets() -> Vec<[i32; 3]> {
    let span = -NEAR_RADIUS..=NEAR_RADIUS;
    let mut out = Vec::new();
    for x in span.clone() {
        for y in span.clone() {
            for z in span.clone() {
                out.push([x, y, z]);
            }
        }
    }
    out
}

impl Around {
    /// 到点且上一轮已答完时，排一轮新的读请求。
    pub(crate) fn look(&mut self, now: u64) {
        if now < self.next_at || !self.out.pending().is_empty() {
            return;
        }
        for chunk in offsets().chunks(MAX_READ) {
            // 整个立方体的请求数低于请求箱上限。
            let _ = self.out.read(chunk.to_vec());
        }
    }

    /// 认领一条读答复；整轮答完时返回这一轮看到的方块。
    /// 下一轮从答完这一轮起算，所以请求没人答时状态与推进步长无关。
    pub(crate) fn answer(
        &mut self,
        now: u64,
        args: &[&str],
    ) -> Result<Option<BTreeSet<String>>, String> {
        let (_, names) = self.out.take_read(args)?;
        self.found.extend(
            names
                .into_iter()
                .filter(|n| NEAR_BLOCKS.contains(&n.as_str())),
        );
        if !self.out.pending().is_empty() {
            return Ok(None);
        }
        self.next_at = now + SCAN_MS;
        Ok(Some(std::mem::take(&mut self.found)))
    }

    /// 距下一轮查看的毫秒数。
    pub(crate) fn due_in(&self, now: u64) -> Option<u64> {
        self.out
            .pending()
            .is_empty()
            .then(|| self.next_at.saturating_sub(now).max(1))
    }

    /// 未答复的请求。
    pub(crate) fn requests(&self) -> Vec<WorldRequest> {
        self.out.pending().to_vec()
    }

    pub(crate) fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend(self.next_at.to_le_bytes());
        self.out.encode_into(out);
        out.push(self.found.len() as u8);
        for name in &self.found {
            out.push(NEAR_BLOCKS.iter().position(|b| b == name).unwrap_or(0) as u8);
        }
    }

    pub(crate) fn decode_from(bytes: &mut &[u8]) -> Result<Self, String> {
        let short = || "蜂箱查看进度过短".to_owned();
        let (at, rest) = bytes.split_first_chunk::<8>().ok_or_else(short)?;
        *bytes = rest;
        let out = Outbox::decode_from(bytes)?;
        let (&count, rest) = bytes.split_first().ok_or_else(short)?;
        let (indexes, rest) = rest
            .split_at_checked(usize::from(count))
            .ok_or_else(short)?;
        *bytes = rest;
        let found = indexes
            .iter()
            .map(|&i| {
                NEAR_BLOCKS
                    .get(usize::from(i))
                    .map(|b| (*b).to_owned())
                    .ok_or_else(|| "蜂箱查看进度错误".to_owned())
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            out,
            found,
            next_at: u64::from_le_bytes(*at),
        })
    }
}
