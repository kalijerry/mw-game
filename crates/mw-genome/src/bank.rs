//! 基因库登记、持久化编解码与品系模板构建规则。

use std::collections::BTreeSet;

use crate::{AlleleIx, Dec, Enc, Gene, Genome, Schema};

type Entry = (String, String, String);
const BANK_VERSION: u8 = 1;

fn entry(s: &Schema, locus: usize, a: AlleleIx) -> Option<Entry> {
    let def = s.loci.get(locus)?;
    let name = &def.alleles.get(usize::from(a))?.id;
    Some((s.kind.clone(), def.id.clone(), name.clone()))
}

/// 已登记等位基因的集合，按 `(种类, 基因位, 等位)` 有序去重存储。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeneBank {
    entries: BTreeSet<Entry>,
}

impl GeneBank {
    /// 创建空基因库。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记指定基因表的基因位与等位；索引无效或已登记时返回 `false`。
    pub fn register(&mut self, s: &Schema, locus: usize, a: AlleleIx) -> bool {
        entry(s, locus, a).is_some_and(|key| self.entries.insert(key))
    }

    /// 查询指定基因表的基因位与等位是否已登记。
    pub fn contains(&self, s: &Schema, locus: usize, a: AlleleIx) -> bool {
        entry(s, locus, a).is_some_and(|key| self.entries.contains(&key))
    }

    /// 统计基因表在库中的收集进度，返回 `(已登记且仍有效的等位数, 基因表等位总数)`。
    pub fn progress(&self, s: &Schema) -> (u32, u32) {
        let total = s.loci.iter().map(|l| l.alleles.len() as u32).sum();
        let known = self
            .entries
            .iter()
            .filter(|(kind, id, a)| {
                *kind == s.kind && s.locus(id).and_then(|i| s.allele(i, a)).is_some()
            })
            .count();
        (known as u32, total)
    }

    /// 将基因库编码为带版本号的确定性二进制字节流。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u8(BANK_VERSION).u32(
            self.entries
                .len()
                .try_into()
                .expect("bank exceeds u32 size"),
        );
        for (kind, id, a) in &self.entries {
            e.str(kind).str(id).str(a);
        }
        e.finish()
    }

    /// 仅做结构解码，供尚未加载当前基因表的调用方使用。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(b);
        if d.u8()? != BANK_VERSION {
            return Err("unknown gene bank version".into());
        }
        let mut bank = Self::new();
        for _ in 0..d.u32()? {
            let (kind, id, a) = (d.str()?, d.str()?, d.str()?);
            if kind.is_empty() || id.is_empty() || a.is_empty() {
                return Err("empty gene bank key".into());
            }
            if !bank.entries.insert((kind.into(), id.into(), a.into())) {
                return Err(format!("duplicate entry {kind}/{id}/{a}"));
            }
        }
        d.finish()?;
        Ok(bank)
    }

    /// 按全部生效基因表解码并过滤已下线条目，返回 `(基因库, 丢弃条目数)`。
    pub fn decode_for(b: &[u8], schemas: &[Schema]) -> Result<(Self, u32), String> {
        let mut bank = Self::decode(b)?;
        let count = bank.entries.len();
        bank.entries.retain(|(kind, id, a)| {
            schemas
                .iter()
                .any(|s| *kind == s.kind && s.locus(id).and_then(|i| s.allele(i, a)).is_some())
        });
        let dropped = (count - bank.entries.len()) as u32;
        Ok((bank, dropped))
    }
}

/// 已通过基因库校验的品系模板。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    /// 基因表种类标识。
    pub kind: String,
    /// 按基因表顺序选定的等位索引列表。
    pub picks: Vec<AlleleIx>,
}

/// 构建品系模板时的缺失项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    /// 指定基因位尚未选定等位。
    NotPicked(String),
    /// 指定基因位所选等位尚未登记进基因库。
    NotRegistered(String),
}

/// 逐位校验基因库后构建品系模板；有缺项时返回全部缺项。
pub fn build_template(
    s: &Schema,
    bank: &GeneBank,
    picks: &[Option<AlleleIx>],
) -> Result<Template, Vec<Gap>> {
    let mut gaps = Vec::new();
    let mut values = Vec::new();
    for (i, locus) in s.loci.iter().enumerate() {
        match picks.get(i).copied().flatten() {
            None => gaps.push(Gap::NotPicked(locus.id.clone())),
            Some(a) if !bank.contains(s, i, a) => gaps.push(Gap::NotRegistered(locus.id.clone())),
            Some(a) => values.push(a),
        }
    }
    if !gaps.is_empty() {
        return Err(gaps);
    }
    Ok(Template {
        kind: s.kind.clone(),
        picks: values,
    })
}

/// 由模板生成全纯合且全位点已鉴定的基因组；模板须由同一基因表构建。
pub fn template_genome(s: &Schema, t: &Template) -> Genome {
    assert_eq!(t.kind, s.kind);
    assert_eq!(t.picks.len(), s.loci.len());
    let genes = t.picks.iter().copied().map(Gene::pure).collect();
    let identified = ((1u64 << s.loci.len()) - 1) as u32;
    Genome { genes, identified }
}
