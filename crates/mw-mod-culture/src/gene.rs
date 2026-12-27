//! 三台部件带来的操作：诱变台上的一对、逐位选定并刻录品系模板、按模板培育。
use super::parts::Part;
use super::{CultureView, Station};
use mw_genome::{
    bio_gene_industry::{write_template, DataCard},
    AlleleIx, Template,
};
use mw_husbandry::bee_genome_bytes;

/// 刻录消耗的空数据卡。
pub(super) const CARD: &str = "data_card";

/// 模板草稿与已刻录的品系模板。
#[derive(Clone, Default)]
pub(super) struct Templates {
    pub(super) draft: Vec<Option<AlleleIx>>,
    pub(super) written: Option<Template>,
}

impl Station {
    /// 部件带来的命令；不归这里的返回 `Ok(false)`。
    pub(super) fn gene_edit(&mut self, op: &str, args: &[&str]) -> Result<bool, String> {
        match (op, args) {
            ("mutate_first", []) => self.mutate_first()?,
            ("template_pick", []) => self.pick_locus()?,
            ("template_write", []) => self.write_card()?,
            ("grow_template", [female]) => self.grow_template(female)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// 取第一只蜂王和第一只雄蜂进诱变舱；开不了工两只都留着。
    fn mutate_first(&mut self) -> Result<(), String> {
        let first = |female| self.female.iter().position(|&f| f == female);
        let (mother, father) = first(true)
            .zip(first(false))
            .ok_or("要一只蜂王和一只雄蜂")?;
        let hex = |i: usize| -> String {
            bee_genome_bytes(&self.genomes[i])
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        };
        let (a, b) = (hex(mother), hex(father));
        self.submit("mutagen", &[&a, &b])?;
        for i in [mother.max(father), mother.min(father)] {
            self.genomes.remove(i);
            self.female.remove(i);
        }
        Ok(())
    }
    /// 把当前选中的性状记进模板草稿的对应位点。
    fn pick_locus(&mut self) -> Result<(), String> {
        self.parts.require(Part::Writer)?;
        let known = self.known();
        let &(locus, allele) = known
            .get(self.pick as usize % known.len().max(1))
            .ok_or("基因库里还没有性状")?;
        self.templates.draft.resize(self.r.schema.loci.len(), None);
        self.templates.draft[locus] = Some(allele);
        Ok(())
    }
    /// 草稿逐位齐了就写进一张空数据卡，卡留在实验室里当模板。
    fn write_card(&mut self) -> Result<(), String> {
        self.parts.require(Part::Writer)?;
        let mut card = DataCard::default();
        write_template(self.r.schema, &self.bank, &self.templates.draft, &mut card)
            .map_err(|_| "模板还有位点没选")?;
        self.io.transfer(CARD, 1, false, self.r)?;
        self.templates.written = card.template;
        Ok(())
    }
    fn grow_template(&mut self, female: &str) -> Result<(), String> {
        let t = self.templates.written.clone().ok_or("还没有品系模板")?;
        let mut args: Vec<String> = t
            .picks
            .iter()
            .enumerate()
            .map(|(i, &a)| self.r.schema.loci[i].alleles[a as usize].id.clone())
            .collect();
        args.push(female.to_owned());
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.submit("grow", &args)
    }
    /// 各位点在草稿里选了什么。
    pub(super) fn draft_names(&self) -> Vec<(String, Option<String>)> {
        self.r
            .schema
            .loci
            .iter()
            .enumerate()
            .map(|(i, locus)| {
                let pick = self.templates.draft.get(i).copied().flatten();
                let name = pick.map(|a| locus.alleles[a as usize].id.clone());
                (locus.id.clone(), name)
            })
            .collect()
    }
}

impl CultureView {
    /// 实验台上蜂王和雄蜂都有，够诱变一次。
    pub fn has_pair(&self) -> bool {
        self.female.contains(&true) && self.female.contains(&false)
    }
}
