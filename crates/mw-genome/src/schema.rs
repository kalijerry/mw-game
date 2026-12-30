//! 基因表结构定义与 JSON 解析校验。

use serde::Deserialize;
use std::collections::BTreeSet;

/// 基因位内等位基因的索引类型。
pub type AlleleIx = u16;

/// 单个等位基因的定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlleleDef {
    /// 等位基因标识（同一基因位内非空且唯一）。
    pub id: String,
    /// 是否为显性等位。
    pub dominant: bool,
}

/// 单个基因位的定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocusDef {
    /// 基因位标识（同一基因表内非空且唯一）。
    pub id: String,
    /// 是否为有序等级位（允许按序升档）。
    pub ordered: bool,
    /// 该位点的等位定义列表（1 至 256 个）。
    pub alleles: Vec<AlleleDef>,
}

/// 某类物种或作物的完整基因表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    /// 基因表种类标识。
    pub kind: String,
    /// 基因位定义列表（至多 32 个）。
    pub loci: Vec<LocusDef>,
}

#[derive(Deserialize)]
struct RawSchema {
    kind: String,
    loci: Vec<RawLocus>,
}

#[derive(Deserialize)]
struct RawLocus {
    id: String,
    #[serde(default)]
    ordered: bool,
    alleles: Vec<RawAllele>,
}

#[derive(Deserialize)]
struct RawAllele {
    id: String,
    dominant: bool,
    #[serde(alias = "order", alias = "rank", alias = "level", alias = "tier")]
    index: Option<usize>,
}

impl Schema {
    /// 从 JSON 解析并校验基因表（非空/唯一标识、位点与等位上限及有序索引连续性）。
    pub fn from_json(s: &str) -> Result<Schema, String> {
        let raw: RawSchema = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if raw.kind.is_empty() {
            return Err("empty schema kind".into());
        }
        let mut loci = Vec::new();
        let mut seen = BTreeSet::new();
        for locus in raw.loci {
            let id = locus.id;
            if id.is_empty() || !seen.insert(id.clone()) {
                return Err(format!("empty or duplicate locus '{id}'"));
            }
            if loci.len() >= 32 {
                return Err(format!("locus '{id}' exceeds the 32-locus limit"));
            }
            if locus.alleles.is_empty() {
                return Err(format!("locus '{id}' has no alleles"));
            }
            let mut alleles = Vec::new();
            let mut names = BTreeSet::new();
            for (i, a) in locus.alleles.into_iter().enumerate() {
                let name = a.id;
                if i >= 256 {
                    return Err(format!("{id}/{name} exceeds the 256-allele limit"));
                }
                if name.is_empty() || !names.insert(name.clone()) {
                    return Err(format!("empty or duplicate allele '{id}/{name}'"));
                }
                if locus.ordered && a.index.is_some_and(|n| n != i) {
                    return Err(format!("invalid index for {id}/{name}, expected {i}"));
                }
                alleles.push(AlleleDef {
                    id: name,
                    dominant: a.dominant,
                });
            }
            loci.push(LocusDef {
                id,
                ordered: locus.ordered,
                alleles,
            });
        }
        Ok(Self {
            kind: raw.kind,
            loci,
        })
    }

    /// 按基因位标识查找其索引。
    pub fn locus(&self, id: &str) -> Option<usize> {
        self.loci.iter().position(|l| l.id == id)
    }

    /// 按基因位索引与等位标识查找等位索引。
    pub fn allele(&self, locus: usize, id: &str) -> Option<AlleleIx> {
        let ix = self
            .loci
            .get(locus)?
            .alleles
            .iter()
            .position(|a| a.id == id)?;
        ix.try_into().ok()
    }
}
