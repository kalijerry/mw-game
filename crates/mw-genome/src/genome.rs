//! 基因对、个体基因组、显隐性表现及校验规则。

use crate::{AlleleIx, Schema};

/// 单个基因位上的一对等位基因索引。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gene {
    /// 首份等位索引（通常来自母本）。
    pub first: AlleleIx,
    /// 次份等位索引（通常来自父本）。
    pub second: AlleleIx,
}

impl Gene {
    /// 构造两份等位相同的纯合基因对。
    pub fn pure(a: AlleleIx) -> Self {
        Self {
            first: a,
            second: a,
        }
    }

    /// 判断两份等位是否相同（纯合）。
    pub fn is_pure(&self) -> bool {
        self.first == self.second
    }
}

/// 个体的完整基因组与已鉴定位点位图（最多支持 32 个基因位）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Genome {
    /// 与基因表顺序对应的基因对列表。
    pub genes: Vec<Gene>,
    /// 已鉴定位点位图（第 `i` 位为 1 表示对应基因位已鉴定）。
    pub identified: u32,
}

/// 基因组校验或修改失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenomeError {
    /// 基因位数量与基因表不一致。
    Length {
        /// 基因表要求的位数。
        want: usize,
        /// 实际携带的位数。
        got: usize,
    },
    /// 基因位或等位索引越界。
    Allele {
        /// 基因位索引。
        locus: usize,
        /// 非法等位索引。
        ix: AlleleIx,
    },
    /// 有序基因位已达最高等位档。
    AtLimit,
    /// 目标基因位不是有序等级位。
    NotOrdered,
}

impl Genome {
    /// 返回指定基因位的表现等位；调用方须先保证基因组已校验且基因位存在。
    ///
    /// 若仅 `second` 为显性则表现 `second`，其余情况表现 `first`。
    pub fn expressed(&self, s: &Schema, locus: usize) -> AlleleIx {
        let gene = self.genes[locus];
        let alleles = &s.loci[locus].alleles;
        if !alleles[gene.first as usize].dominant && alleles[gene.second as usize].dominant {
            gene.second
        } else {
            gene.first
        }
    }

    /// 校验基因位数量及全部等位索引是否符合基因表。
    pub fn validate(&self, s: &Schema) -> Result<(), GenomeError> {
        if self.genes.len() != s.loci.len() {
            return Err(GenomeError::Length {
                want: s.loci.len(),
                got: self.genes.len(),
            });
        }
        for (locus, gene) in self.genes.iter().enumerate() {
            for ix in [gene.first, gene.second] {
                if ix as usize >= s.loci[locus].alleles.len() {
                    return Err(GenomeError::Allele { locus, ix });
                }
            }
        }
        Ok(())
    }

    /// 将指定基因位标记为已鉴定；索引越界或 `>= 32` 时忽略。
    pub fn identify(&mut self, locus: usize) {
        if locus < self.genes.len() && locus < 32 {
            self.identified |= 1 << locus;
        }
    }

    /// 查询指定基因位是否已鉴定；索引越界或 `>= 32` 时返回 `false`。
    pub fn is_identified(&self, locus: usize) -> bool {
        locus < self.genes.len() && locus < 32 && self.identified & (1 << locus) != 0
    }
}
