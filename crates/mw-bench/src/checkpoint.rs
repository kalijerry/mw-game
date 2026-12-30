//! 状态摘要计算、观察检查点与差异对比。

use std::collections::{BTreeMap, BTreeSet};
/// 用于计算确定性 64 位摘要的增量散列器。
pub struct Digester(u64);
impl Default for Digester {
    fn default() -> Self {
        Self::new()
    }
}
impl Digester {
    /// 使用固定初始值创建新的摘要散列器。
    pub fn new() -> Self {
        Self(0xcbf29ce484222325)
    }
    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        for byte in b {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        }
        self
    }
    /// 按小端字节序混入一个 64 位无符号整数。
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    /// 先混入 32 位小端字节长度，再混入字符串 UTF-8 字节。
    pub fn str(&mut self, s: &str) -> &mut Self {
        self.bytes(&(s.len() as u32).to_le_bytes())
            .bytes(s.as_bytes())
    }
    /// 返回当前累积得到的 64 位摘要值。
    pub fn finish(&self) -> u64 {
        self.0
    }
}
/// 某一游戏时刻采集到的原始状态观察值。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// 观察所对应的游戏时间戳（单位：毫秒）。
    pub at_ms: u64,
    /// 按字段名排序记录的状态数值映射。
    pub fields: BTreeMap<String, i64>,
}
impl Observation {
    /// 基于时间戳与有序字段键值对计算确定性摘要。
    pub fn digest(&self) -> u64 {
        let mut d = Digester::new();
        d.u64(self.at_ms);
        for (name, &v) in &self.fields {
            d.str(name).u64(v as u64);
        }
        d.finish()
    }
}
/// 附带确定性摘要的状态观察检查点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// 检查点所对应的游戏时间戳（单位：毫秒）。
    pub at_ms: u64,
    /// 由时间戳与字段集合计算出的 64 位摘要。
    pub digest: u64,
    /// 检查点记录的状态数值映射。
    pub fields: BTreeMap<String, i64>,
}
impl From<Observation> for Checkpoint {
    fn from(o: Observation) -> Self {
        Self {
            at_ms: o.at_ms,
            digest: o.digest(),
            fields: o.fields,
        }
    }
}
/// 两组检查点在某一时刻上的摘要与字段差异。
#[derive(Debug, PartialEq, Eq)]
pub struct Divergence {
    /// 发生差异的游戏时间戳（单位：毫秒）。
    pub at_ms: u64,
    /// 左侧检查点摘要；缺失时记为 `0`。
    pub left: u64,
    /// 右侧检查点摘要；缺失时记为 `0`。
    pub right: u64,
    /// 存在差异的字段列表，元素为 `(字段名, 左侧值, 右侧值)`，缺失一侧为 `None`。
    pub fields: Vec<(String, Option<i64>, Option<i64>)>,
}
/// 按时间戳对齐并对比两组检查点，返回所有存在差异的时刻与字段明细。
pub fn compare(a: &[Checkpoint], b: &[Checkpoint]) -> Vec<Divergence> {
    let mut rows = BTreeMap::new();
    for c in a {
        rows.entry(c.at_ms).or_insert((None, None)).0 = Some(c);
    }
    for c in b {
        rows.entry(c.at_ms).or_insert((None, None)).1 = Some(c);
    }
    let mut diff = Vec::new();
    for (at_ms, (l, r)) in rows {
        if l == r {
            continue;
        }
        let keys: BTreeSet<_> = l
            .iter()
            .chain(r.iter())
            .flat_map(|c| c.fields.keys())
            .collect();
        let fields = keys
            .into_iter()
            .filter_map(|k| {
                let a = l.and_then(|c| c.fields.get(k)).copied();
                let b = r.and_then(|c| c.fields.get(k)).copied();
                (a != b).then(|| (k.clone(), a, b))
            })
            .collect();
        diff.push(Divergence {
            at_ms,
            left: l.map_or(0, |c| c.digest),
            right: r.map_or(0, |c| c.digest),
            fields,
        });
    }
    diff
}
