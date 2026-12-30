//! 双亲杂交后代性状的概率预览与图谱行查询。

use crate::Ratio;
use mw_genome::{offspring_dist, AlleleIx, Genome, MutationTable, Schema, SiteView};
use std::collections::{BTreeMap, BTreeSet};

/// 期望在后代指定位点达成的性状条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// 后代表现型等于指定等位基因。
    Expressed(AlleleIx),
    /// 后代成对基因中至少包含指定等位基因。
    Contains(AlleleIx),
}
/// 单个基因位点上的目标性状条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// 目标基因位点索引。
    pub locus: usize,
    /// 该位点期望满足的性状条件。
    pub want: Want,
}
/// 概率预览可选的突变表与场地环境输入。
#[derive(Clone, Copy)]
pub struct MutInput<'a> {
    /// 突变规则表。
    pub table: &'a MutationTable,
    /// 用于核验突变规则条件的场地环境视图。
    pub site: &'a dyn SiteView,
}
/// 目标性状组合的可达性与精确概率预览结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    /// 存在未鉴定的目标位点，列出锁定的位点索引。
    Locked(Vec<usize>),
    /// 单代杂交无法直接达成目标。
    Unreachable {
        /// 所需等位基因可出现但无法同代达成时为 `true`。
        needs_more_generations: bool,
    },
    /// 单代杂交可直接达成目标及其精确概率。
    Reach {
        /// 精确的最简分数概率。
        ratio: Ratio,
        /// 向下取整的万分比概率（`0..=10000`）。
        basis_points: u16,
        /// 概率大于零但不足万分之一时为 `true`。
        below_one_bp: bool,
        /// 期望尝试次数（概率倒数向上取整，上限 `u64::MAX`）。
        tries: u64,
    },
}
/// 图谱中匹配当前双亲表现型的一条突变规则展示行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasRow {
    /// 突变规则在表中的行索引。
    pub row: usize,
    /// 已获得该结果等位基因时显示其索引，否则隐藏为 `None`。
    pub result: Option<AlleleIx>,
    /// 触发该规则的万分比概率。
    pub chance: u16,
}

fn parents(s: &Schema, a: &Genome, b: &Genome, i: usize) -> (AlleleIx, AlleleIx) {
    (a.expressed(s, i), b.expressed(s, i))
}

/// 查询匹配双亲表现型的突变图谱行；任一亲本未鉴定该位点时返回空列表。
pub fn atlas_rows(
    t: &MutationTable,
    s: &Schema,
    a: &Genome,
    b: &Genome,
    obtained: &BTreeSet<AlleleIx>,
) -> Vec<AtlasRow> {
    if !a.is_identified(t.locus) || !b.is_identified(t.locus) {
        return Vec::new();
    }
    let pair = parents(s, a, b, t.locus);
    t.rules
        .iter()
        .enumerate()
        .filter(|(_, r)| r.matches(pair))
        .map(|(row, r)| AtlasRow {
            row,
            result: obtained.contains(&r.result).then_some(r.result),
            chance: r.chance,
        })
        .collect()
}

fn branches(
    s: &Schema,
    a: &Genome,
    b: &Genome,
    i: usize,
    m: Option<MutInput>,
) -> Vec<(Option<AlleleIx>, Ratio)> {
    let mut paths = Vec::new();
    let mut left = Ratio::new(1, 1);
    if let Some(input) = m.filter(|v| v.table.locus == i) {
        let pair = parents(s, a, b, i);
        for row in &input.table.rules {
            if left.num == 0 {
                break;
            }
            if !row.matches(pair) || !row.missing(input.site).is_empty() {
                continue;
            }
            let chance = u128::from(row.chance);
            paths.push((Some(row.result), left.mul(Ratio::new(chance, 10000))));
            left = left.mul(Ratio::new(10000 - chance, 10000));
        }
    }
    paths.push((None, left));
    paths
}

/// 计算双亲杂交一次同时满足全部目标条件的精确概率与可达性。
pub fn preview(
    s: &Schema,
    mother: &Genome,
    father: &Genome,
    targets: &[Target],
    m: Option<MutInput>,
) -> Preview {
    let mut grouped = BTreeMap::new();
    for t in targets {
        grouped.entry(t.locus).or_insert_with(Vec::new).push(t.want);
    }
    let locked: Vec<_> = grouped
        .keys()
        .copied()
        .filter(|&i| !mother.is_identified(i) || !father.is_identified(i))
        .collect();
    if !locked.is_empty() {
        return Preview::Locked(locked);
    }
    let mut ratio = Ratio::new(1, 1);
    let mut all_present = true;
    let mut child = mother.clone();
    for (i, wants) in grouped {
        let mut exact = Ratio::new(0, 1);
        let mut present = false;
        for (replacement, p) in branches(s, mother, father, i, m) {
            if p.num == 0 {
                continue;
            }
            let mut paths = 0;
            for (mut g, weight) in offspring_dist(mother.genes[i], father.genes[i]) {
                if let Some(a) = replacement {
                    g.first = a;
                }
                let contains = |a| g.first == a || g.second == a;
                if !wants.iter().all(|w| match *w {
                    Want::Contains(a) | Want::Expressed(a) => contains(a),
                }) {
                    continue;
                }
                present = true;
                child.genes[i] = g;
                if wants.iter().all(|w| match *w {
                    Want::Contains(_) => true,
                    Want::Expressed(a) => child.expressed(s, i) == a,
                }) {
                    paths += weight;
                }
            }
            exact = exact.add(p.mul(Ratio::new(u128::from(paths), 4)));
        }
        ratio = ratio.mul(exact);
        all_present &= present;
    }
    if let Some(tries) = ratio.tries() {
        let basis_points = ratio.basis_points();
        Preview::Reach {
            ratio,
            basis_points,
            below_one_bp: basis_points == 0,
            tries,
        }
    } else {
        Preview::Unreachable {
            needs_more_generations: all_present,
        }
    }
}
