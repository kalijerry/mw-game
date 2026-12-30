//! 野生植物定义、可再生采集点状态、区域筛选与菜园抽选规则。

use mw_genome::{purpose, Climate, Dec, Enc, Roller, Window};

/// 野生植物采集点的静态定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildDef {
    /// 野生植物标识。
    pub id: String,
    /// 可出现的气候窗口。
    pub window: Window,
    /// 采摘后再生所需游戏毫秒数。
    pub regen_ms: u64,
    /// 每次采摘产出件数。
    pub amount: u32,
}

/// 按游戏时间戳记录再生进度的单个野生采集点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegenSpot {
    ready_at_ms: u64,
}

impl RegenSpot {
    /// 在 `now_ms` 尝试采集；已就绪则返回产出件数并设定下次就绪时刻，否则返回剩余等待毫秒。
    pub fn harvest(&mut self, d: &WildDef, now_ms: u64) -> Result<u32, u64> {
        let wait = self.remaining_ms(now_ms);
        if wait != 0 {
            return Err(wait);
        }
        self.ready_at_ms = now_ms.saturating_add(d.regen_ms);
        Ok(d.amount)
    }
    /// 返回距下次可采集还剩的毫秒数（已就绪为 0）。
    pub fn remaining_ms(&self, now_ms: u64) -> u64 {
        self.ready_at_ms.saturating_sub(now_ms)
    }
    /// 将再生就绪时刻写入版本 1 二进制流。
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1).u64(self.ready_at_ms);
    }
    /// 从版本 1 二进制流解码再生采集点状态。
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        crate::codec::version(d)?;
        Ok(Self {
            ready_at_ms: d.u64()?,
        })
    }
}

/// 返回在给定气候 `c` 下可出现的所有野生植物定义下标。
pub fn region_plants(defs: &[WildDef], c: Climate) -> Vec<usize> {
    defs.iter()
        .enumerate()
        .filter(|(_, d)| d.window.check(c).is_ok())
        .map(|(i, _)| i)
        .collect()
}

/// 校验若干初始气候下，每组候选中是否至少有一种野生植物可出现；缺失时返回以 `|` 连接的组描述。
pub fn check_starts(
    defs: &[WildDef],
    starts: &[Climate],
    need_any: &[&[&str]],
) -> Result<(), Vec<String>> {
    let gaps: Vec<_> = need_any
        .iter()
        .filter(|group| {
            !defs.iter().any(|d| {
                group.contains(&d.id.as_str()) && starts.iter().any(|&c| d.window.check(c).is_ok())
            })
        })
        .map(|group| group.join("|"))
        .collect();
    if gaps.is_empty() {
        Ok(())
    } else {
        Err(gaps)
    }
}

/// 使用确定性随机从非空本地作物品种列表中独立有放回抽选 3 个下标。
pub fn garden_draw(crops: &[u16], r: &mut dyn Roller) -> [u16; 3] {
    assert!(!crops.is_empty());
    std::array::from_fn(|i| {
        let roll = u64::from(r.next(purpose::CROPS | (8 + i as u32)));
        crops[(roll * crops.len() as u64 / 10_000) as usize]
    })
}
