//! 实验室作业类型、配方定义、提交指令与校验逻辑。

use crate::recipes::valid_amounts;
use mw_genome::{
    force_mutate, inherit, inject, raise_ordered, sample_allele, template_genome, AlleleIx,
    GeneBank, Genome, KeyedRoller, Missing, MutationTable, Schema, SiteView, Template,
};
use serde::Deserialize;
use std::collections::BTreeSet;

/// 实验室设备支持的作业类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    /// 培养菌种。
    Incubate,
    /// 采样并读出指定基因位点的表现型。
    Sample,
    /// 向个体基因组注入已登记的等位基因。
    Inject,
    /// 逐级提升有序基因位点的档位。
    Acclimate,
    /// 对双亲杂交并按突变表强制触发突变。
    Mutagen,
    /// 按已登记模板培育完整基因组个体。
    Grow,
}
/// 单类实验室作业的耗时、功耗与物料规格。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct JobSpec {
    /// 对应的作业类型。
    pub kind: JobKind,
    /// 单步耗时，单位为游戏毫秒。
    pub duration_ms: u64,
    /// 运行所需功率，单位为瓦。
    pub power_w: u32,
    /// 每步消耗的物料标识与数量。
    pub inputs: Vec<(String, u32)>,
    /// 作业完成时产出的副产物标识与数量。
    #[serde(default)]
    pub byproducts: Vec<(String, u32)>,
    /// 完成一次作业所需的步数（仅驯化可大于 1）。
    #[serde(default = "one")]
    pub steps: u32,
}
fn one() -> u32 {
    1
}
/// 实验室各类作业规格集合。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct LabRules {
    /// 已配置的作业规格列表。
    pub specs: Vec<JobSpec>,
}
impl LabRules {
    /// 从 JSON 解析作业规格，并校验类型唯一性、正耗时与物料数量。
    pub fn from_json(s: &str) -> Result<Self, String> {
        let r: Self = serde_json::from_str(s).map_err(|e| e.to_string())?;
        let mut kinds = BTreeSet::new();
        for job in &r.specs {
            if !kinds.insert(job.kind)
                || job.duration_ms == 0
                || job.steps == 0
                || (job.steps != 1 && job.kind != JobKind::Acclimate)
                || !valid_amounts(&job.inputs, 1)
                || !valid_amounts(&job.byproducts, 1)
            {
                return Err(format!("invalid job {:?}", job.kind));
            }
        }
        Ok(r)
    }
}

/// 提交到实验室队列的作业指令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// 培养指定菌种。
    Incubate {
        /// 目标菌种标识。
        strain: String,
    },
    /// 采样指定个体与基因位点。
    Sample {
        /// 待采样的个体基因组。
        genome: Genome,
        /// 目标基因位点索引。
        locus: usize,
    },
    /// 向个体指定位点注入等位基因。
    Inject {
        /// 待修改的个体基因组。
        genome: Genome,
        /// 目标基因位点索引。
        locus: usize,
        /// 待注入的等位基因索引。
        allele: AlleleIx,
    },
    /// 驯化提升个体指定有序位点的档位。
    Acclimate {
        /// 待驯化的个体基因组。
        genome: Genome,
        /// 目标基因位点索引。
        locus: usize,
    },
    /// 以双亲基因组进行诱变杂交。
    Mutagen {
        /// 母本基因组。
        mother: Genome,
        /// 父本基因组。
        father: Genome,
    },
    /// 按模板培育新个体。
    Grow {
        /// 各位点的已登记等位基因模板。
        template: Template,
        /// 是否培育为雌性个体。
        female: bool,
    },
}
/// 实验室作业完成的产出结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// 培养出的菌种标识。
    Strain(String),
    /// 采样得到的位点与表现型等位基因。
    Sample {
        /// 被采样的基因位点索引。
        locus: usize,
        /// 读出的表现型等位基因索引。
        allele: AlleleIx,
    },
    /// 生成或改造后的个体基因组。
    Genome(Genome),
}
/// 提交实验室作业失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitErr {
    /// 指令类型、架构或参数与当前设备不匹配。
    WrongDevice,
    /// 队列已达上限。
    QueueFull,
    /// 所需等位基因尚未登记到基因库。
    NotRegistered(String),
    /// 有序基因位点已达上限，无法继续驯化。
    AtLimit,
    /// 缺少突变表或当前双亲与场地不满足任何突变规则。
    NoRow(Vec<(usize, Vec<Missing>)>),
}
/// 提交与推进实验室作业所需的外部上下文。
pub struct Ctx<'a> {
    /// 物种基因组架构定义。
    pub schema: &'a Schema,
    /// 已登记等位基因库。
    pub bank: &'a GeneBank,
    /// 可选的突变规则表，用于诱变作业。
    pub table: Option<&'a MutationTable>,
    /// 场地环境视图，用于核验突变条件。
    pub site: &'a dyn SiteView,
}

impl Order {
    pub(crate) fn kind(&self) -> JobKind {
        match self {
            Self::Incubate { .. } => JobKind::Incubate,
            Self::Sample { .. } => JobKind::Sample,
            Self::Inject { .. } => JobKind::Inject,
            Self::Acclimate { .. } => JobKind::Acclimate,
            Self::Mutagen { .. } => JobKind::Mutagen,
            Self::Grow { .. } => JobKind::Grow,
        }
    }
    pub(crate) fn output(&self) -> &str {
        match self {
            Self::Incubate { strain } => strain,
            Self::Sample { .. } => "sample",
            Self::Grow { female: false, .. } => "base:bee_drone",
            Self::Grow { female: true, .. } | Self::Mutagen { .. } => "base:bee_princess",
            _ => "individual",
        }
    }

    pub(crate) fn validate(&self, c: &Ctx) -> Result<(), SubmitErr> {
        let s = c.schema;
        let valid = |g: &Genome| g.validate(s).map_err(|_| SubmitErr::WrongDevice);
        let registered = |i: usize, a: AlleleIx| {
            let l = s.loci.get(i).ok_or(SubmitErr::WrongDevice)?;
            let name = &l.alleles.get(a as usize).ok_or(SubmitErr::WrongDevice)?.id;
            if !c.bank.contains(s, i, a) {
                return Err(SubmitErr::NotRegistered(name.clone()));
            }
            Ok(())
        };
        match self {
            Self::Incubate { strain } => {
                if strain.is_empty() {
                    return Err(SubmitErr::WrongDevice);
                }
            }
            Self::Sample { genome, locus } => {
                valid(genome)?;
                if *locus >= s.loci.len() {
                    return Err(SubmitErr::WrongDevice);
                }
            }
            Self::Inject {
                genome,
                locus,
                allele,
            } => {
                valid(genome)?;
                registered(*locus, *allele)?;
            }
            Self::Acclimate { genome, locus } => {
                valid(genome)?;
                raise_ordered(s, &mut genome.clone(), *locus).map_err(|_| SubmitErr::AtLimit)?;
            }
            Self::Grow { template, .. } => {
                if template.kind != s.kind || template.picks.len() != s.loci.len() {
                    return Err(SubmitErr::WrongDevice);
                }
                for (i, &a) in template.picks.iter().enumerate() {
                    registered(i, a)?;
                }
            }
            Self::Mutagen { mother, father } => {
                valid(mother)?;
                valid(father)?;
                let t = c.table.ok_or_else(|| SubmitErr::NoRow(Vec::new()))?;
                if t.locus >= s.loci.len() {
                    return Err(SubmitErr::WrongDevice);
                }
                force_mutate(s, t, mother, father, c.site, &mut mother.clone())
                    .map_err(SubmitErr::NoRow)?;
            }
        }
        Ok(())
    }

    pub(crate) fn prepare(&self, c: &Ctx, mut roller: KeyedRoller) -> Result<Done, SubmitErr> {
        self.validate(c)?;
        let s = c.schema;
        Ok(match self {
            Self::Incubate { strain } => Done::Strain(strain.clone()),
            Self::Sample { genome, locus } => Done::Sample {
                locus: *locus,
                allele: sample_allele(s, genome, *locus),
            },
            Self::Inject {
                genome,
                locus,
                allele,
            } => {
                let mut g = genome.clone();
                inject(s, &mut g, *locus, *allele).map_err(|_| SubmitErr::WrongDevice)?;
                Done::Genome(g)
            }
            Self::Acclimate { genome, locus } => {
                let mut g = genome.clone();
                raise_ordered(s, &mut g, *locus).map_err(|_| SubmitErr::AtLimit)?;
                Done::Genome(g)
            }
            Self::Mutagen { mother, father } => {
                let mut g = inherit(s, mother, father, &mut roller);
                force_mutate(s, c.table.unwrap(), mother, father, c.site, &mut g)
                    .map_err(SubmitErr::NoRow)?;
                Done::Genome(g)
            }
            Self::Grow { template, .. } => Done::Genome(template_genome(s, template)),
        })
    }
}
