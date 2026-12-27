//! 装卸：到站卸空，停着的车按设备台数往上装。

use std::collections::BTreeSet;

use crate::site::{within, Railway};
use crate::station::{Delivered, Equipment, Stall, StationIo, HAUL_DISTANCE};
use crate::stock::{Cargo, Loco, Wagon};
use crate::Pos;

impl Railway {
    /// 取走上次以来的交货记录。
    pub fn take_delivered(&mut self) -> Delivered {
        std::mem::take(&mut self.delivered)
    }

    /// 到站先卸空；没卸完时返回 `Err`，带上卡住的原因（正在卸为 `None`）。
    pub(crate) fn unload(
        &mut self,
        home: Pos,
        here: Pos,
        equipment: &[u32; 6],
        io: &mut dyn StationIo,
    ) -> Result<(), Option<Stall>> {
        let ash = Cargo::Item(self.rules.ash);
        let other = self.partner(home);
        let far = other.is_some_and(|p| !within(home, p, HAUL_DISTANCE - 1));
        let Some(train) = self.trains.get_mut(&home) else {
            return Err(None);
        };
        if train.ash > 0 {
            train.ash -= io.put(here, ash, train.ash);
        }
        // 起点站刚装上的货不往回卸。
        if !train.unloading {
            return Ok(());
        }
        let mut stall = None;
        let mut moved = false;
        let mut left = *equipment;
        for car in train.cars.iter_mut().filter(|c| c.loaded() > 0) {
            let Some(i) = serving(&left, car.wagon, false) else {
                if serving(equipment, car.wagon, false).is_none() {
                    stall = Some(Stall::NoUnloader(car.wagon));
                }
                continue;
            };
            left[i] -= 1;
            let mut budget = Equipment::ALL[i].rate();
            for (&cargo, n) in car.load.iter_mut() {
                let put = io.put(here, cargo, (*n).min(budget));
                *n -= put;
                if far && put > 0 {
                    *self.delivered.cargo.entry(cargo).or_default() += put;
                }
                budget -= put;
                moved |= put > 0;
            }
            car.load.retain(|_, n| *n > 0);
        }
        train.unloading = train.loaded() > 0;
        if train.unloading {
            return Err(stall.or((!moved).then_some(Stall::OutputFull)));
        }
        if far && moved {
            self.delivered.trips[train.loco as usize] += 1;
        }
        Ok(())
    }

    /// 给停着的车装货，燃料留够这一趟。返回缺什么设备。
    pub(crate) fn fill(
        &mut self,
        home: Pos,
        here: Pos,
        (mine, theirs): (&[u32; 6], &[u32; 6]),
        fuel: &[(Cargo, u64)],
        io: &mut dyn StationIo,
    ) -> Option<Stall> {
        let rolling: BTreeSet<Cargo> = Loco::ALL
            .iter()
            .map(|&l| self.loco_item(l))
            .chain(Wagon::ALL.iter().map(|&w| self.wagon_item(w)))
            .collect();
        let train = self.trains.get_mut(&home)?;
        let mut left = *mine;
        let mut stall = None;
        let mut spare = train.limit.saturating_sub(train.weight());
        let mut have = io.stock(here);
        for (cargo, n) in have.iter_mut() {
            if let Some(&(_, keep)) = fuel.iter().find(|f| f.0 == *cargo) {
                *n = n.saturating_sub(keep);
            }
        }
        for car in &mut train.cars {
            if serving(mine, car.wagon, true).is_none() {
                stall = Some(Stall::NoLoader(car.wagon));
                continue;
            }
            if serving(theirs, car.wagon, false).is_none() {
                stall = Some(Stall::NoUnloader(car.wagon));
                continue;
            }
            let Some(i) = serving(&left, car.wagon, true) else {
                continue;
            };
            let mut budget = Equipment::ALL[i].rate().min(car.room(spare));
            if budget == 0 {
                continue;
            }
            left[i] -= 1;
            for (cargo, n) in have.iter_mut() {
                let fits = match *cargo {
                    Cargo::Fluid(_) => car.wagon == Wagon::Tank,
                    Cargo::Item(item) => !rolling.contains(cargo) && io.class(item) == car.wagon,
                };
                if !fits || budget == 0 {
                    continue;
                }
                let before = car.weight();
                let got = io.take(here, *cargo, (*n).min(budget));
                if got > 0 {
                    *car.load.entry(*cargo).or_default() += got;
                    *n -= got;
                    budget -= got;
                    spare = spare.saturating_sub(car.weight() - before);
                }
            }
        }
        stall
    }
}

/// 还有空闲的、能伺候这种车的设备序号。
fn serving(left: &[u32; 6], wagon: Wagon, load: bool) -> Option<usize> {
    (0..6).find(|&i| left[i] > 0 && Equipment::ALL[i].serves(wagon, load))
}
