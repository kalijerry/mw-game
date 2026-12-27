//! 站点的结算与开批：推进培养罐和实验台，记下产出。
use super::{Part, Station};
use mw_culture::{Done, Lab, StallReason};

impl Station {
    pub(super) fn settle(&mut self) {
        let v = self.vat.advance_to(self.at, &self.r.vat, &mut self.io);
        self.energy = self.energy.saturating_add(v.power_ms);
        self.vat_stall = v.stall;
        let l = self
            .lab
            .advance_to(self.at, &self.r.lab, &self.r.ctx(&self.bank), &mut self.io);
        self.energy = self.energy.saturating_add(l.power_ms);
        self.lab_stall = l.stall;
        for (_, key, n) in l.byproducts {
            self.io.credit(key, n);
        }
        for (_, out) in l.done {
            match out {
                Done::Sample { locus, allele } => {
                    self.bank.register(self.r.schema, locus, allele);
                    self.milestones.sampled = true;
                    self.milestones.archived = true;
                }
                Done::Genome(g) => {
                    self.genomes.push(g);
                    self.female.push(self.pending_female);
                    self.mark_genome_done();
                }
                Done::Strain(id) => self.io.credit(id, 1),
            }
        }
        // 罐产物在当前时刻才可用于下一笔实验，不能补算上个时间段。
        if !v.produced.is_empty() {
            self.milestones.cultured = true;
            for (key, n) in v.produced {
                self.io.credit(key, n);
            }
            if matches!(self.lab_stall, Some(StallReason::Supply { .. })) {
                self.lab_stall = self
                    .lab
                    .advance_to(self.at, &self.r.lab, &self.r.ctx(&self.bank), &mut self.io)
                    .stall;
            }
        }
    }
    /// 开一批实验；实验台忙或条件不符时不改变任何东西。
    pub(super) fn submit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        match op {
            "mutagen" => self.parts.require(Part::Chamber)?,
            "grow" => self.parts.require(Part::Vat)?,
            _ => {}
        }
        if self.lab.queued() != 0 || self.genomes.len() >= 256 {
            return Err("实验台忙或个体槽满".into());
        }
        let (kind, order) = self.r.order(op, args)?;
        // 培育命令末位是性别；其余实验默认产出蜂王。
        self.pending_female = op != "grow" || args.last() != Some(&"false");
        self.serial = self.serial.checked_add(1).ok_or("实验序号耗尽")?;
        self.last_job = kind;
        self.lab = Lab::new(kind, self.serial, 0, 1);
        let ctx = self.r.ctx(&self.bank);
        self.lab
            .advance_to(self.at, &self.r.lab, &ctx, &mut self.io);
        self.lab.submit(order, &ctx).map_err(|e| format!("{e:?}"))?;
        Ok(())
    }
}
