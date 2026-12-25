//! 培养罐参数查询、杂交概率预览（`preview`/`ratio`）与培养—取样—注入—驯化—入库里程碑。
//!
//! 全部复用 `mw_culture::bio_culture_vat`、`mw_culture::preview` 与 `mw_culture::ratio` 的纯整数规则。

use crate::{rules::Rules, CultureView, Station};
pub use mw_culture::bio_culture_vat::{
    incubation_cost, is_strain as is_core_strain, residue_micro, tubes_done,
    vat_rules_from_entries, Incubation, BASE_POWER_W, COLONY_CAP, GROUP_COLONY, HAND_TIME_X,
    INCUBATE_HONEY_QUARTERS, INCUBATE_MS, INCUBATE_PUREE_QUARTERS, RESIDUE_ACCOMPANY_MICRO,
    RESIDUE_TRACE_MICRO, SHIFT_POWER_W, STRAINS as CORE_STRAINS, VAT_MACHINE,
};
pub use mw_culture::{
    atlas_rows, preview, AtlasRow, JobKind, MutInput, Preview, Ratio, Target, Want,
};
use mw_genome::{AlleleIx, GeneBank, Genome, Schema};
use mw_husbandry::{bee_genome_from_hex, bee_mutations, bee_schema};
use std::collections::BTreeSet;

/// 培养罐核心常量摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VatConstants {
    /// 每组菌群数量。
    pub group_colony: u32,
    /// 一级罐体菌群上限。
    pub colony_cap: u32,
    /// 基础功率（每秒瓦数）。
    pub base_power_w: u32,
    /// 每偏离气候一档增加的功率（每秒瓦数）。
    pub shift_power_w: u32,
    /// 发酵缸相对培养罐的时长倍数。
    pub hand_time_x: u64,
    /// 培养箱单管时长（游戏毫秒）。
    pub incubate_ms: u64,
}

/// 返回 `mw_culture::bio_culture_vat` 中定义的培养罐常量摘要。
pub const fn vat_constants() -> VatConstants {
    VatConstants {
        group_colony: GROUP_COLONY,
        colony_cap: COLONY_CAP,
        base_power_w: BASE_POWER_W,
        shift_power_w: SHIFT_POWER_W,
        hand_time_x: HAND_TIME_X,
        incubate_ms: INCUBATE_MS,
    }
}

/// 杂交概率预览的紧凑只读视图，便于 HUD 与测试直接核对。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSummary {
    /// 涉及未鉴定位点（若非空表示锁住，需先取样鉴定）。
    pub locked_loci: Vec<usize>,
    /// 目标在当前亲本组合下是否不可达。
    pub unreachable: bool,
    /// 不可达时是否因需要更多代际才能凑齐。
    pub needs_more_generations: bool,
    /// 精确概率分数。
    pub ratio: Option<Ratio>,
    /// 向下取整的万分点概率。
    pub basis_points: u16,
    /// 概率是否严格小于万分之一。
    pub below_one_bp: bool,
    /// 期望达到目标所需的最少尝试次数（`ceil(1/p)`）。
    pub tries: u64,
}

/// 将 [`Preview`] 转换为紧凑只读摘要 [`PreviewSummary`]。
pub fn summarize_preview(p: &Preview) -> PreviewSummary {
    match p {
        Preview::Locked(loci) => PreviewSummary {
            locked_loci: loci.clone(),
            unreachable: false,
            needs_more_generations: false,
            ratio: None,
            basis_points: 0,
            below_one_bp: false,
            tries: 0,
        },
        Preview::Unreachable {
            needs_more_generations,
        } => PreviewSummary {
            locked_loci: Vec::new(),
            unreachable: true,
            needs_more_generations: *needs_more_generations,
            ratio: None,
            basis_points: 0,
            below_one_bp: false,
            tries: 0,
        },
        Preview::Reach {
            ratio,
            basis_points,
            below_one_bp,
            tries,
        } => PreviewSummary {
            locked_loci: Vec::new(),
            unreachable: false,
            needs_more_generations: false,
            ratio: Some(*ratio),
            basis_points: *basis_points,
            below_one_bp: *below_one_bp,
            tries: *tries,
        },
    }
}

/// 使用蜂基因表（可选带突变表）计算双亲杂交目标的精确概率预览。
pub fn preview_cross(
    mother: &Genome,
    father: &Genome,
    targets: &[Target],
    with_mutations: bool,
) -> Preview {
    let schema = bee_schema();
    let rules = with_mutations.then(Rules::get).and_then(Result::ok);
    let mut_input = rules.map(|r| MutInput {
        table: bee_mutations(),
        site: r,
    });
    preview(schema, mother, father, targets, mut_input)
}

/// 从十六进制基因组与可读位点/性状名计算杂交概率预览。
/// `targets` 每项为 `(位点名, 性状名, 是否要求显性表达)`。
pub fn preview_cross_from_hex(
    mother_hex: &str,
    father_hex: &str,
    targets: &[(&str, &str, bool)],
    with_mutations: bool,
) -> Result<Preview, String> {
    let schema = bee_schema();
    let mother = bee_genome_from_hex(mother_hex)?;
    let father = bee_genome_from_hex(father_hex)?;
    let parsed: Vec<Target> = targets
        .iter()
        .map(|&(locus_name, allele_name, expressed)| {
            let locus = schema.locus(locus_name).ok_or("未知位点")?;
            let allele = schema.allele(locus, allele_name).ok_or("未知性状")?;
            Ok(Target {
                locus,
                want: if expressed {
                    Want::Expressed(allele)
                } else {
                    Want::Contains(allele)
                },
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(preview_cross(&mother, &father, &parsed, with_mutations))
}

/// 列出双亲在蜂突变表下匹配的图鉴行。
pub fn preview_mutation_rows(
    mother: &Genome,
    father: &Genome,
    obtained: &BTreeSet<AlleleIx>,
) -> Vec<AtlasRow> {
    atlas_rows(bee_mutations(), bee_schema(), mother, father, obtained)
}

/// 培养—取样—注入—驯化—入库里程碑标记。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CultureMilestones {
    /// 培养：培养罐已完成至少一批产出。
    pub cultured: bool,
    /// 取样：实验室已完成至少一次取样。
    pub sampled: bool,
    /// 注入：实验室已完成至少一次基因注入。
    pub injected: bool,
    /// 驯化：实验室已完成至少一次环境驯化。
    pub acclimated: bool,
    /// 培育/诱变：实验室已完成至少一次诱变或定向培育。
    pub domesticated: bool,
    /// 入库：基因库已收录至少一个等位基因。
    pub archived: bool,
}

impl CultureMilestones {
    /// 是否尚未达成任何步骤。
    pub fn is_empty(self) -> bool {
        !self.cultured
            && !self.sampled
            && !self.injected
            && !self.acclimated
            && !self.domesticated
            && !self.archived
    }
    /// 培养—取样—注入—驯化—入库全链路是否完成。
    pub fn pipeline_complete(self) -> bool {
        self.cultured && self.sampled && self.injected && self.acclimated && self.archived
    }
    /// 打包为单字节位域。
    pub(crate) fn to_bits(self) -> u8 {
        u8::from(self.cultured)
            | (u8::from(self.sampled) << 1)
            | (u8::from(self.injected) << 2)
            | (u8::from(self.acclimated) << 3)
            | (u8::from(self.domesticated) << 4)
            | (u8::from(self.archived) << 5)
    }
    /// 从单字节位域解包。
    pub(crate) fn from_bits(bits: u8) -> Result<Self, String> {
        if bits & !0b11_1111 != 0 {
            return Err("培养里程碑位域非法".into());
        }
        Ok(Self {
            cultured: (bits & (1 << 0)) != 0,
            sampled: (bits & (1 << 1)) != 0,
            injected: (bits & (1 << 2)) != 0,
            acclimated: (bits & (1 << 3)) != 0,
            domesticated: (bits & (1 << 4)) != 0,
            archived: (bits & (1 << 5)) != 0,
        })
    }
}

/// 统计基因库中至少收录 1 个等位基因的位点数与总位点数。
pub(crate) fn bank_locus_coverage(bank: &GeneBank, schema: &Schema) -> (u32, u32) {
    let total = schema.loci.len() as u32;
    let covered = schema
        .loci
        .iter()
        .enumerate()
        .filter(|(i, l)| (0..l.alleles.len() as u16).any(|a| bank.contains(schema, *i, a)))
        .count() as u32;
    (covered, total)
}

pub(crate) fn job_kind_to_u8(kind: JobKind) -> u8 {
    match kind {
        JobKind::Sample => 0,
        JobKind::Inject => 1,
        JobKind::Acclimate => 2,
        JobKind::Mutagen => 3,
        JobKind::Grow => 4,
        JobKind::Incubate => 5,
    }
}

pub(crate) fn job_kind_from_u8(v: u8) -> Result<JobKind, String> {
    Ok(match v {
        0 => JobKind::Sample,
        1 => JobKind::Inject,
        2 => JobKind::Acclimate,
        3 => JobKind::Mutagen,
        4 => JobKind::Grow,
        5 => JobKind::Incubate,
        _ => return Err("未知培养任务类型".into()),
    })
}

impl Station {
    pub(crate) fn mark_genome_done(&mut self) {
        match self.last_job {
            JobKind::Inject => self.milestones.injected = true,
            JobKind::Acclimate => self.milestones.acclimated = true,
            JobKind::Mutagen | JobKind::Grow => self.milestones.domesticated = true,
            JobKind::Sample | JobKind::Incubate => {}
        }
    }
}

impl CultureView {
    /// 查询培养罐核心常量摘要。
    pub const fn vat_constants() -> VatConstants {
        vat_constants()
    }
    /// 计算指定双亲与目标的精确杂交概率预览。
    pub fn preview_cross(
        &self,
        mother: &Genome,
        father: &Genome,
        targets: &[Target],
        with_mutations: bool,
    ) -> Preview {
        preview_cross(mother, father, targets, with_mutations)
    }
    /// 预览站点个体槽中前两只个体的杂交概率分布；不足两只返回 `None`。
    pub fn preview_first_pair(&self, targets: &[Target], with_mutations: bool) -> Option<Preview> {
        let mother = self.genomes.first()?;
        let father = self.genomes.get(1)?;
        Some(preview_cross(mother, father, targets, with_mutations))
    }
    /// 列出指定双亲的突变图鉴行（按传入已获得物种等位基因集标记）。
    pub fn preview_mutation_rows(
        &self,
        mother: &Genome,
        father: &Genome,
        obtained: &BTreeSet<AlleleIx>,
    ) -> Vec<AtlasRow> {
        preview_mutation_rows(mother, father, obtained)
    }
    /// 关键位点收录是否全部完成（每个位点至少收录 1 个等位基因）。
    pub fn key_loci_complete(&self) -> bool {
        self.bank_loci_total > 0 && self.bank_loci_covered >= self.bank_loci_total
    }
}
