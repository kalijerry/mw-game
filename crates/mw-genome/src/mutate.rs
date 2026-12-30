//! 突变规则表解析、环境与概率判定以及定向强制突变。

use crate::{purpose, AlleleIx, Cond, Gene, Genome, Missing, Roller, Schema, SiteView, ROLL_RANGE};
use serde::Deserialize;

/// 单条基因突变规则。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutationRule {
    /// 触发规则的双亲表现等位对（忽略父母顺序）。
    pub parents: (AlleleIx, AlleleIx),
    /// 命中后的目标等位索引。
    pub result: AlleleIx,
    /// 命中阈值（范围 `0..=ROLL_RANGE`，掷骰值严格小于该值时命中）。
    pub chance: u16,
    /// 突变前必须满足的环境条件列表。
    pub conds: Vec<Cond>,
}

impl MutationRule {
    /// 判断双亲表现等位对是否匹配本规则（顺序无关）。
    pub fn matches(&self, pair: (AlleleIx, AlleleIx)) -> bool {
        self.parents == pair || self.parents == (pair.1, pair.0)
    }

    /// 收集当前场地不满足本规则条件的全部缺项。
    pub fn missing(&self, site: &dyn SiteView) -> Vec<Missing> {
        self.conds.iter().filter_map(|c| c.missing(site)).collect()
    }
}

/// 绑定到单个基因位的突变规则表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutationTable {
    /// 规则作用的目标基因位索引。
    pub locus: usize,
    /// 按声明顺序依次求值的突变规则列表。
    pub rules: Vec<MutationRule>,
}

#[derive(Deserialize)]
struct Input {
    locus: String,
    rules: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    parents: (String, String),
    result: String,
    chance: u16,
    #[serde(default)]
    conds: Vec<Cond>,
}

impl MutationTable {
    /// 从 JSON 解析并校验针对指定基因表的突变规则表。
    pub fn from_json(s: &Schema, json: &str) -> Result<Self, String> {
        let input: Input = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let id = input.locus;
        let locus = s
            .locus(&id)
            .ok_or_else(|| format!("unknown locus '{id}'"))?;
        let mut rules = Vec::new();
        for (i, row) in input.rules.into_iter().enumerate() {
            // The stable purpose includes a 16-bit row index.
            if i > u16::MAX as usize || row.chance > ROLL_RANGE {
                return Err(format!("invalid row index or chance at {id}/{i}"));
            }
            if let Some(c) = row.conds.iter().find(|c| !c.valid()) {
                return Err(format!("invalid threshold at {id}/{i}: {c:?}"));
            }
            if row
                .conds
                .iter()
                .filter(|c| matches!(c, Cond::Fluid { .. }))
                .count()
                > 1
            {
                return Err(format!("multiple fluid costs at {id}/{i}"));
            }
            let resolve = |a: &str| {
                s.allele(locus, a)
                    .ok_or_else(|| format!("unknown allele {id}/{a} at row {i}"))
            };
            rules.push(MutationRule {
                parents: (resolve(&row.parents.0)?, resolve(&row.parents.1)?),
                result: resolve(&row.result)?,
                chance: row.chance,
                conds: row.conds,
            });
        }
        Ok(Self { locus, rules })
    }

    fn parents(&self, s: &Schema, mother: &Genome, father: &Genome) -> (AlleleIx, AlleleIx) {
        (
            mother.expressed(s, self.locus),
            father.expressed(s, self.locus),
        )
    }

    fn select(
        &self,
        pair: (AlleleIx, AlleleIx),
        site: &dyn SiteView,
        mut rolls: Option<&mut dyn Roller>,
    ) -> MutateReport {
        let mut report = MutateReport::default();
        for (i, rule) in self.rules.iter().enumerate() {
            if !rule.matches(pair) {
                continue;
            }
            let missing = rule.missing(site);
            if !missing.is_empty() {
                report.blocked.push((i, missing));
                continue;
            }
            if let Some(r) = rolls.as_mut() {
                let value = r.next(purpose::mutate(i as u16));
                report.rolled.push((i, value));
                if value >= rule.chance {
                    continue;
                }
            }
            report.hit = Some(i);
            report.fluid = rule.conds.iter().find_map(|c| match c {
                Cond::Fluid { name, micro } => Some((name.clone(), *micro)),
                _ => None,
            });
            break;
        }
        report
    }
}

/// 一次突变求值的结果明细。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MutateReport {
    /// 命中的规则索引（若有）。
    pub hit: Option<usize>,
    /// 命中规则要求的流体消耗 `(流体标识, 微份)`（若有）。
    pub fluid: Option<(String, u32)>,
    /// 等位匹配但被环境条件阻塞的规则索引及其缺项列表。
    pub blocked: Vec<(usize, Vec<Missing>)>,
    /// 实际执行掷骰的 `(规则索引, 骰值)` 记录。
    pub rolled: Vec<(usize, u16)>,
}

/// 按双亲表现等位对依次检查匹配规则、环境条件与随机骰，返回求值报告。
pub fn mutate_rows(
    t: &MutationTable,
    pair: (AlleleIx, AlleleIx),
    site: &dyn SiteView,
    r: &mut dyn Roller,
) -> MutateReport {
    t.select(pair, site, Some(r))
}

/// 以双亲表现等位对求值突变；若命中则覆写子代目标基因位的 `first` 等位。
pub fn mutate_child(
    s: &Schema,
    t: &MutationTable,
    mother: &Genome,
    father: &Genome,
    site: &dyn SiteView,
    r: &mut dyn Roller,
    child: &mut Genome,
) -> MutateReport {
    let report = mutate_rows(t, t.parents(s, mother, father), site, r);
    if let Some(i) = report.hit {
        child.genes[t.locus].first = t.rules[i].result;
    }
    report
}

/// 不掷骰，选取首条等位匹配且条件满足的规则并将子代目标基因位写为纯合结果。
///
/// 返回命中的规则索引；若无可用规则则返回所有被阻塞记录。
pub fn force_mutate(
    s: &Schema,
    t: &MutationTable,
    mother: &Genome,
    father: &Genome,
    site: &dyn SiteView,
    child: &mut Genome,
) -> Result<usize, Vec<(usize, Vec<Missing>)>> {
    let report = t.select(t.parents(s, mother, father), site, None);
    let i = report.hit.ok_or(report.blocked)?;
    child.genes[t.locus] = Gene::pure(t.rules[i].result);
    Ok(i)
}
