//! 单台机器的蒸汽传动台位：取水机、小锅炉、蒸汽机经变速箱带着它。给流体线以外的跑法用。

use super::{drive, Stage};
use crate::bot::{Bot, Stuck};
use mw_world::BlockPos;

/// 台位摆不成时最多换几处，每处挪多远。
const TRIES: usize = 8;
const HOP: i32 = 10;

/// 摆好的一套台位。
pub(crate) struct Rig {
    /// 机器主格。
    pub(crate) home: BlockPos,
    boiler: BlockPos,
}

impl Bot {
    /// 在身边找平地摆 `machine` 和带它的蒸汽传动；零件、燃料和水开作弊发。
    pub(crate) fn steam_rig(&mut self, machine: &str) -> Result<Rig, Stuck> {
        let stage = Stage {
            machine: machine.to_owned(),
            product: String::new(),
            items: Vec::new(),
            inputs: Vec::new(),
            ml_in: 0,
            out: 1,
            feed: 1,
            gases: Vec::new(),
            vent: None,
        };
        let plan = drive::layout(&[stage], &[self.footprint(machine)]);
        let mut need = std::collections::BTreeMap::<&str, u32>::new();
        for (item, _) in &plan.pieces {
            *need.entry(item.as_str()).or_default() += 1;
        }
        // 野外地形高低不平：可能走不过去，水坑也可能漏。摆不成、抽不上水都换个地方。
        let boiler = plan.boiler.ok_or("台位里没有锅炉")?;
        let mut why = String::new();
        for turn in 0..TRIES {
            if turn > 0 {
                self.diary.note(format!("台位没摆成，换地方：{why}"));
                let [dx, dz] = [[1, 0], [0, 1], [-1, 0], [0, -1]][turn % 4];
                let away = self.cell().offset([dx * HOP, 0, dz * HOP]);
                // 走不到原定那格也没关系，挪了地方就行。
                let _ = self.go(crate::path::mid(away), &move |_, p| {
                    (p.x - away.x).abs() <= 2 && (p.z - away.z).abs() <= 2
                });
            }
            // 上一处的桶可能倒掉了水，拆回来的零件也可能没捡全：缺多少补多少。
            self.give("bucket_water", 1)?;
            for (&item, &n) in &need {
                let held = self.have(item);
                if held < n {
                    self.give(item, n - held)?;
                }
            }
            let origin = match self.lay(&plan, false) {
                Ok(origin) => origin,
                Err(e) => {
                    why = e;
                    continue;
                }
            };
            let rig = Rig {
                home: origin,
                boiler: origin.offset(boiler),
            };
            self.tend(&rig, drive::FUEL_LOT)?;
            self.wait(10.0);
            let wet = |w: mw_play::MachineWindow| w.tanks.iter().any(|t| t.amount > 0);
            if self.window(rig.boiler).is_some_and(wet) {
                return Ok(rig);
            }
            why = "锅炉抽不上水".to_owned();
            self.tear_down(origin, &plan.pieces)?;
        }
        Err(why)
    }

    /// 给台位的锅炉添 `n` 块煤；已经塞满时不算失败。
    pub(crate) fn tend(&mut self, rig: &Rig, n: u32) -> Result<(), Stuck> {
        // 手里有就用手里的：回回新发，塞不进锅炉的煤会把背包占满。
        let held = self.have(drive::FUEL);
        if held < n {
            self.give(drive::FUEL, n - held)?;
        }
        self.face(rig.boiler)?;
        let _ = self.insert(rig.boiler, drive::FUEL, n);
        Ok(())
    }
}
