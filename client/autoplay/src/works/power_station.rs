//! 蒸汽动力站小工程：接单、分期交料、成套箱运到工地、拿图纸，造绕缆机绕出第一批电缆。
//! 两张台子和绕缆机都靠蒸汽传动，不用电缆。要交的货、台子和传动零件开作弊发下。

use crate::bot::{Bot, Stuck};
use crate::fluid::Rig;

/// 工程每一期要交的货。
const PHASES: [&[(&str, u32)]; 2] = [
    &[
        ("firebrick", 1024),
        ("tube_steel", 512),
        ("boiler_firebox_t2", 4),
        ("boiler_water_tank_t2", 4),
    ],
    &[
        ("steam_engine_t1", 4),
        ("drive_shaft", 256),
        ("gear_brass", 512),
        ("tube_brass", 256),
        ("conveyor", 256),
    ],
];
const CRATE: &str = "era_power_crate";
const CRATES: u32 = 4;
const PLAN: &str = "era_plan_electric";
/// 绕多少电缆；和原来直接发的一批一样多。
const CABLES: u32 = 64;
/// 开工前背包至少空这么多格。
const SLOTS: usize = 14;
/// 工地台要离合同台这么远以上，多走几格留余量。
const SITE_AWAY: i32 = 56;
/// 一期从交齐到发箱最多等这么多游戏秒。
const PATIENCE: f64 = 18_000.0;

impl Bot {
    /// 进电气时代要过的一关：没有绕缆机、手里也没电缆时，做完动力站工程绕出第一批。
    pub fn first_cables(&mut self) -> Result<(), Stuck> {
        if self.have("cable") > 0 || self.placed("cable_winder").is_some() {
            return Ok(());
        }
        // 传动零件和要交的货要占十来格。
        if self.room() < SLOTS {
            self.stow()?;
            eprintln!("  动力站开工前背包空 {} 格", self.room());
        }
        self.run_power_station().map(|_| ())
    }

    /// 做完动力站工程并绕出电缆，返回手里多出的电缆数。
    pub(crate) fn run_power_station(&mut self) -> Result<u32, Stuck> {
        let before = self.have("cable");
        // 这里验的是工程流程和接线：等检测要很久，怪物和过夜都先不管。
        self.peaceful()?;
        self.skip_night_wait = true;
        self.give("iron_pick", 1)?;
        self.give("dirt", 64)?;
        self.give("bucket", 1)?;
        let desk = self.steam_rig("contract_desk")?;
        self.give("contract_bench", 1)?;
        self.place_bench(&desk)?;
        let away = desk.home.offset([SITE_AWAY, 0, 0]);
        self.go(crate::path::mid(away), &move |_, p| p.x >= away.x)?;
        let site = self.steam_rig("contract_site")?;
        self.order_at(&desk, "contract_take:era_steam")?;
        for (at, lot) in PHASES.iter().enumerate() {
            for &(item, n) in *lot {
                self.deliver(&desk, item, n)?;
            }
            self.note_station(format!("动力站第 {} 期交齐", at + 1));
            self.await_output(&desk, CRATE, CRATES)?;
            self.note_station(format!("动力站第 {} 期发箱", at + 1));
            self.hand_over(&site)?;
        }
        self.await_output(&site, PLAN, 1)?;
        self.wind_first_cables()?;
        let got = self.have("cable").saturating_sub(before);
        self.book.mark_stocked(&self.items, "cable");
        Ok(got)
    }

    /// 检测台摆在合同台北面够得着的平地上：野外地形高低不平，挨个找。
    fn place_bench(&mut self, desk: &Rig) -> Result<(), Stuck> {
        let spots = [-2, -3, -4].into_iter();
        let spots = spots.flat_map(|z| [0, 1, -1, 2, -2].map(|x| desk.home.offset([x, 0, z])));
        let flat: Vec<_> = spots
            .filter(|p| self.is_solid(p.offset([0, -1, 0])) && !self.is_solid(*p) && !self.wet(*p))
            .collect();
        let mut why = "合同台旁没处摆检测台".to_owned();
        for spot in flat {
            match self.place_firmly("contract_bench", spot) {
                Ok(()) => return Ok(()),
                Err(e) => why = e,
            }
        }
        Err(why)
    }

    /// 把成套箱放进工地台，直到它收走：传动冷着时放进去会原样躺着。
    fn hand_over(&mut self, site: &Rig) -> Result<(), Stuck> {
        for round in 0..20 {
            self.tend(site, 16)?;
            self.face(site.home)?;
            if self.have(CRATE) > 0 {
                self.insert(site.home, CRATE, self.have(CRATE))?;
            }
            self.wait(60.0);
            let held = self.have(CRATE);
            let _ = self.withdraw(site.home, CRATE, CRATES);
            self.wait(1.0);
            let still = self.have(CRATE).saturating_sub(held);
            self.note_station(format!("工地台第 {} 分钟还剩 {still} 箱没收", round + 1));
            if still == 0 {
                return Ok(());
            }
        }
        Err("工地台一直不收成套箱".to_owned())
    }

    /// 按台子页面上的按钮。
    fn order_at(&mut self, desk: &Rig, key: &str) -> Result<(), Stuck> {
        self.tend(desk, 16)?;
        self.wait(20.0);
        self.face(desk.home)?;
        self.configure(desk.home, &format!("{}{key}", mw_play::SITE_SPEC))
    }

    /// 交 `n` 件 `item`：进货格满了就添煤等检测台消化。
    fn deliver(&mut self, desk: &Rig, item: &str, n: u32) -> Result<(), Stuck> {
        let mut left = n;
        let mut waited = 0.0;
        while left > 0 {
            let lot = left.min(64);
            if self.have(item) < lot {
                self.give(item, lot - self.have(item))?;
            }
            let had = self.have(item);
            self.face(desk.home)?;
            let put = self.insert(desk.home, item, lot);
            let gone = had.saturating_sub(self.have(item));
            left = left.saturating_sub(gone);
            if left == 0 || gone > 0 && left.is_multiple_of(128) {
                self.note_station(format!("交 {item} 还差 {left}"));
            }
            if gone == 0 {
                waited += 60.0;
                if waited > PATIENCE {
                    return Err(format!(
                        "合同台不收 {item}：{}",
                        put.err().unwrap_or_default()
                    ));
                }
                self.tend(desk, 8)?;
                self.wait(60.0);
            }
        }
        Ok(())
    }

    /// 等台子出货格里有 `n` 件 `item`，然后把出货格取空。
    fn await_output(&mut self, rig: &Rig, item: &str, n: u32) -> Result<(), Stuck> {
        let mut waited = 0.0;
        let mut got = 0;
        loop {
            self.face(rig.home)?;
            got += self.take_named(rig.home, item, n - got);
            if got >= n {
                return Ok(());
            }
            if waited > PATIENCE || self.late() {
                return Err(format!("等了 {waited:.0} 秒台子只出 {got}/{n} 件 {item}"));
            }
            self.tend(rig, 8)?;
            self.wait(60.0);
            waited += 60.0;
            if waited % 600.0 == 0.0 {
                self.note_station(format!("等 {item} 已 {waited:.0} 秒"));
            }
        }
    }

    /// 拿图纸造绕缆机，带上传动绕出第一批电缆。
    fn wind_first_cables(&mut self) -> Result<(), Stuck> {
        let way = self.book.ways("cable_winder").first().cloned();
        let way = way.ok_or("绕缆机没有做法")?;
        for (item, n) in &way.inputs {
            if item != PLAN {
                self.give(item, *n)?;
            }
            // 图纸是工地台上领的，其余是发的：告诉做法表手里就有。
            self.book.mark_stocked(&self.items, item);
        }
        self.give("workbench", 1)?;
        self.get("cable_winder", 1)?;
        let winder = self.steam_rig("cable_winder")?;
        self.give("wire", CABLES / 2)?;
        self.give("plate_brass", CABLES / 4)?;
        self.face(winder.home)?;
        self.insert(winder.home, "wire", CABLES / 2)?;
        self.insert(winder.home, "plate_brass", CABLES / 4)?;
        self.await_output(&winder, "cable", CABLES)
    }

    fn note_station(&mut self, line: String) {
        eprintln!(
            "  {line}（游戏 {}）",
            crate::diary::clock(self.diary.all.total())
        );
        self.diary.note(line);
    }
}
