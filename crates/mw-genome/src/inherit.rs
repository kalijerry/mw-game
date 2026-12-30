//! 双亲孟德尔遗传分布与确定性子代采样规则。

use crate::{purpose, Gene, Genome, Roller, Schema, ROLL_RANGE};

/// 计算单个基因位双亲等权重的四种后代组合。
///
/// 母本选择位于高位，父本选择位于低位；即使组合相同也保留各自独立路径。
pub fn offspring_dist(mother: Gene, father: Gene) -> [(Gene, u32); 4] {
    std::array::from_fn(|i| {
        let first = [mother.first, mother.second][i >> 1];
        let second = [father.first, father.second][i & 1];
        (Gene { first, second }, 1)
    })
}

/// 按基因表逐位从双亲各取一份等位生成子代基因组；新个体所有位点均为未鉴定。
pub fn inherit(s: &Schema, mother: &Genome, father: &Genome, r: &mut dyn Roller) -> Genome {
    let genes = (0..s.loci.len())
        .map(|i| {
            let maternal = usize::from(r.next(purpose::inherit(i as u8, 0)) >= ROLL_RANGE / 2);
            let paternal = usize::from(r.next(purpose::inherit(i as u8, 1)) >= ROLL_RANGE / 2);
            offspring_dist(mother.genes[i], father.genes[i])[maternal * 2 + paternal].0
        })
        .collect();
    Genome {
        genes,
        identified: 0,
    }
}
