//! 培养罐和实验室共享站点仓库、分路限功率，批次输入由规则库一次扣除。
//! 操作后跟 x y z。place 建站，inoculate 菌种，store 物品 件数（从背包放入，菌种即接种），stock/take 物品 数量，unload 物品 件数（出货），power 罐瓦数 实验室瓦数，
//! temp 温度，nutrient 开关。实验个体是蜂（十六进制基因组，记作 g）：sample g 位点，inject g 位点 性状，
//! load queen|drone g 放入个体，eject 取出第一只。next_target 换注入目标，inject_first 与 acclimate_first 位点 改造第一只。acclimate g 位点，mutagen 母 父，grow 各位点性状 性别，incubate 菌种。collect 序号 返回基因组字节。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod gene;
mod io;
mod parts;
mod persist;
mod query;
mod rules;
mod run;
mod specimen;
mod supply;
mod view;
use gene::Templates;
use io::{Inventory, LAB_W, VAT_W};
use mw_culture::{Lab, StallReason, Vat, VatStall};
use mw_genome::{GeneBank, Genome};
use mw_runtime::{
    sites::{parse, Site, SiteViews, Sites},
    BuildError, Builder, Module,
};
use parts::Parts;
pub use parts::{Part, PART_BLOCKS, PART_SCAN_MS};
pub use query::*;
use rules::Rules;
use std::num::NonZeroU64;
pub use supply::{SUPPLY_BATCH, SUPPLY_ITEMS};
pub use view::CultureView;
/// 培养站点系统及存档域。
pub const CULTURE_ID: &str = "base:culture";
/// 按坐标访问独立培养站点。
pub type CultureSnapshot = SiteViews<CultureView>;
/// 每个站点各有一台培养罐、一个实验台和一个基因库。
pub struct CultureModule;
impl Module for CultureModule {
    fn id(&self) -> &'static str {
        CULTURE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let r = Rules::get().map_err(BuildError::Invalid)?;
        let reg = b.registry();
        reg.kind("block");
        reg.kind("item");
        reg.ids("block", rules::CULTURE_BLOCKS.map(String::from))?;
        reg.ids(
            "item",
            r.vat
                .strains
                .iter()
                .map(|d| format!("base:strain_{}", d.id)),
        )?;
        b.system(Sites::<Station>::new(b.seed()))
    }
}
#[derive(Clone)]
struct Station {
    r: &'static Rules,
    vat: Vat,
    lab: Lab,
    bank: GeneBank,
    genomes: Vec<Genome>,
    female: Vec<bool>,
    /// 实验台上这批产出的性别。
    pending_female: bool,
    pick: u32,
    io: Inventory,
    at: u64,
    energy: u64,
    serial: u64,
    vat_stall: Option<VatStall>,
    lab_stall: Option<StallReason>,
    last_job: JobKind,
    milestones: CultureMilestones,
    parts: Parts,
    templates: Templates,
}
impl Site for Station {
    const ID: &'static str = CULTURE_ID;
    type View = CultureView;
    fn place(args: &[&str]) -> Result<Self, String> {
        if !args.is_empty() {
            return Err("建站无需额外参数".into());
        }
        Ok(Self {
            r: Rules::get()?,
            vat: Vat::new(false),
            lab: Lab::new(JobKind::Sample, 0, 0, 1),
            bank: GeneBank::new(),
            genomes: vec![],
            female: vec![],
            pending_female: true,
            pick: 0,
            io: Inventory::new(),
            at: 0,
            energy: 0,
            serial: 0,
            vat_stall: Some(VatStall::NoStrain),
            lab_stall: None,
            last_job: JobKind::Sample,
            milestones: CultureMilestones::default(),
            // 放下就看一次周围，不用等第一个扫描周期。
            parts: {
                let mut parts = Parts::default();
                parts.look(0);
                parts
            },
            templates: Templates::default(),
        })
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        if op == "world" {
            self.parts.answer(self.at, args)?;
            // 只有发酵缸时按手工缸算。
            self.vat.set_hand(!self.parts.has(Part::Culture));
            self.settle();
            return Ok(vec![]);
        }
        if self.gene_edit(op, args)? {
            self.settle();
            return Ok(vec![]);
        }
        match (op, args) {
            ("inoculate", [key]) => self.inoculate(key)?,
            ("store", [id, n]) => match id.strip_prefix(supply::STRAIN_PREFIX) {
                Some(strain) if parse::<u32>(n)? == 1 => self.inoculate(strain)?,
                Some(_) => return Err("一次接种一份菌种".into()),
                None => self.io.transfer(id, parse(n)?, true, self.r)?,
            },
            ("load", [sex, hex]) => self.load_specimen(sex, hex)?,
            ("eject", []) => return self.eject_specimen(),
            ("next_target", []) => self.next_target()?,
            ("inject_first", []) => self.rework(None)?,
            ("acclimate_first", [locus]) => self.rework(Some(locus))?,
            ("remove", []) => {
                let id = self.vat.remove_strain()?;
                self.settle();
                return Ok(id.into_bytes());
            }
            // unload：宿主把成品搬进出货盘。
            ("stock" | "take" | "unload", [id, n]) => {
                self.io.transfer(id, parse(n)?, op == "stock", self.r)?
            }
            // 宿主按电网分配喂 `power 0|1`；两个数的写法分路限功率，供测试与脚本。
            ("power", [on]) => {
                let on = match *on {
                    "0" => false,
                    "1" => true,
                    _ => return Err("供电应为 0 或 1".into()),
                };
                (self.io.vat_w, self.io.lab_w) = if on { (VAT_W, LAB_W) } else { (0, 0) };
            }
            ("power", [vat, lab]) => {
                self.io.vat_w = parse(vat)?;
                self.io.lab_w = parse(lab)?;
            }
            ("nutrient", [flag]) => self.io.nutrient = parse(flag)?,
            ("temp", [t]) => {
                let n = parse(t)?;
                if n > 4 {
                    return Err("温度超出档位".into());
                }
                self.vat.set_target_temp(Some(n));
            }
            ("collect", [n]) => {
                let i = parse::<usize>(n)?;
                if i >= self.genomes.len() {
                    return Err("个体不存在".into());
                }
                let g = self.genomes.remove(i);
                self.female.remove(i);
                let mut e = mw_genome::Enc::new();
                mw_genome::write_genome(&mut e, self.r.schema, &g);
                return Ok(e.finish());
            }
            _ => {
                self.submit(op, args)?;
            }
        }
        self.settle();
        Ok(vec![])
    }
    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        self.at += to - from;
        self.settle();
        self.parts.look(self.at);
        true
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        self.next_cycle()
            .into_iter()
            .chain(self.parts.due_in(self.at))
            .min()
            .and_then(NonZeroU64::new)
    }
    fn view(&self) -> CultureView {
        let (bank_loci_covered, bank_loci_total) =
            query::bank_locus_coverage(&self.bank, self.r.schema);
        CultureView {
            colony: self.vat.colony(),
            vat_stall: self.vat_stall.clone(),
            lab_stall: self.lab_stall.clone(),
            busy: self.lab.queued() != 0,
            bank: self.bank.progress(self.r.schema),
            bank_loci_covered,
            bank_loci_total,
            milestones: self.milestones,
            genomes: self.genomes.clone(),
            female: self.female.clone(),
            target: self.target(),
            stock: self.io.stock.clone(),
            energy: self.energy,
            powered: self.io.vat_w > 0 || self.io.lab_w > 0,
            parts: Part::ALL
                .into_iter()
                .filter(|&p| self.parts.has(p))
                .collect(),
            draft: self.draft_names(),
            template: self.templates.written.is_some(),
            requests: self.parts.requests(),
        }
    }
    fn encode(&self) -> Vec<u8> {
        self.save()
    }
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::load(bytes)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "culture",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["culture"],
    domains: &[CULTURE_ID],
};
