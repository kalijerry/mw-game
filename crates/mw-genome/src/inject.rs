//! 表现等位取样、纯合基因注入与有序基因位升档操作。

use crate::{AlleleIx, Gene, Genome, GenomeError, Schema};

/// 读取指定基因位当前表现出的等位索引。
pub fn sample_allele(s: &Schema, g: &Genome, locus: usize) -> AlleleIx {
    g.expressed(s, locus)
}

/// 校验基因组与目标等位后，将指定基因位写为纯合 `a` 并标记为已鉴定。
pub fn inject(s: &Schema, g: &mut Genome, locus: usize, a: AlleleIx) -> Result<(), GenomeError> {
    g.validate(s)?;
    if s.loci
        .get(locus)
        .and_then(|l| l.alleles.get(a as usize))
        .is_none()
    {
        return Err(GenomeError::Allele { locus, ix: a });
    }
    g.genes[locus] = Gene::pure(a);
    g.identify(locus);
    Ok(())
}

/// 将有序基因位的表现等位提升一档并写为纯合，返回新等位索引。
pub fn raise_ordered(s: &Schema, g: &mut Genome, locus: usize) -> Result<AlleleIx, GenomeError> {
    g.validate(s)?;
    let def = s
        .loci
        .get(locus)
        .filter(|l| l.ordered)
        .ok_or(GenomeError::NotOrdered)?;
    let next = g
        .expressed(s, locus)
        .checked_add(1)
        .filter(|&n| (n as usize) < def.alleles.len())
        .ok_or(GenomeError::AtLimit)?;
    g.genes[locus] = Gene::pure(next);
    Ok(next)
}
