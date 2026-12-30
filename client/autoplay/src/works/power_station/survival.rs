//! 在原存档做动力站。合同台、工地台和绕缆机用直接相邻的风机带动。

use super::{CABLES, PATIENCE, PLAN, REWARDS, SITE_AWAY, SITE_MIN, SLOTS};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use crate::power::FLAT;
use mw_world::{BlockPos, Coord};

mod stock;

const DESK: &str = "contract_desk";
const BENCH: &str = "contract_bench";
const SITE: &str = "contract_site";
const WIND: &str = "wind_hub";
const WINDER: &str = "cable_winder";
const RETRIES: usize = 3;

impl Bot {
    /// 进电气时代前，在原世界完成动力站并取得第一批电缆。
    pub fn first_cables(&mut self) -> Result<(), Stuck> {
        if self.have("cable") > 0 {
            return Ok(());
        }
        // 主循环尚未开始下一里程碑，给工程单独留出备料和结算时间。
        let deadline = self.deadline;
        self.deadline = self.diary.all.total() + PATIENCE * (REWARDS.len() as f64 + 2.0);
        let result = self.build_station_and_wind();
        self.deadline = deadline;
        result
    }

    fn build_station_and_wind(&mut self) -> Result<(), Stuck> {
        self.fetch("cable", 1);
        if self.have("cable") > 0 {
            return Ok(());
        }
        if self.room() < SLOTS {
            self.stow()?;
        }
        if let Some(at) = self.placed(WINDER) {
            self.station_face(at)?;
            if !self.has_wind(at) {
                self.add_wind(at, 0)?;
            }
            return self.station_get("cable", 1);
        }
        self.recover_station_stock(WINDER, 1);
        if self.have(WINDER) == 0 {
            self.recover_station_stock(PLAN, 1);
            if self.have(PLAN) == 0 {
                self.complete_station_contract()?;
            }
            self.book.mark_stocked(&self.items, PLAN);
        }
        self.prepare_station_pair(WINDER)?;
        self.place_station_with_wind(WINDER, None)?;
        self.station_get("cable", CABLES)
    }

    fn complete_station_contract(&mut self) -> Result<(), Stuck> {
        self.prepare_station_pair(DESK)?;
        let desk = self.place_station_with_wind(DESK, None)?;
        self.station_get(BENCH, 1)?;
        self.station_face(desk)?;
        self.place_bench(desk)?;

        // 先备齐工地设备再出发，避免找料把代玩带回近处的工位。
        self.prepare_station_pair(SITE)?;
        let site = self.place_station_with_wind(SITE, Some(desk))?;

        self.station_button(desk, "contract_take:era_steam")?;
        for (phase, reward) in REWARDS.into_iter().enumerate() {
            self.supply_station_phase(desk)?;
            self.note_station(format!("动力站第 {} 期待封箱", phase + 1));
            self.haul_station_phase(desk, site, reward)?;
            self.note_station(format!("动力站第 {} 期工地收下", phase + 1));
        }
        Ok(())
    }

    fn prepare_station_pair(&mut self, item: &str) -> Result<(), Stuck> {
        self.station_get(item, 1)?;
        self.keep(item, 1);
        let prepared = self.station_get(WIND, 1);
        self.release(item, 1);
        prepared?;
        self.station_get(item, 1)
    }

    fn place_station_with_wind(
        &mut self,
        item: &str,
        away_from: Option<BlockPos>,
    ) -> Result<BlockPos, Stuck> {
        let min_x: Coord = away_from.map_or(Coord::MIN, |desk| desk.x + SITE_MIN);
        let pair = |bot: &Self, feet: BlockPos| {
            FLAT.iter().find_map(|d| {
                let at = feet.offset([2 * d[0], 0, 2 * d[2]]);
                let wind = at.offset(*d);
                let fits = at.x >= min_x && bot.stands(at) && !bot.shades(at);
                (fits && bot.takes_wind(wind, at)).then_some((at, wind))
            })
        };
        if away_from.is_none() && pair(self, self.cell()).is_none() {
            self.seek_yard()?;
        }
        let aim = away_from.map_or_else(|| self.cell(), |desk| desk.offset([SITE_AWAY, 0, 0]));
        self.go(mid(aim), &|bot, p| pair(bot, p).is_some())?;
        let (at, wind) = pair(self, self.cell()).ok_or("动力站找不到露天台位")?;
        self.place_firmly(item, at)?;
        self.place_firmly(WIND, wind)?;
        Ok(at)
    }

    fn station_button(&mut self, at: BlockPos, key: &str) -> Result<(), Stuck> {
        self.station_face(at)?;
        self.configure(at, &format!("{}{key}", mw_play::SITE_SPEC))
    }

    fn station_get(&mut self, item: &str, want: u32) -> Result<(), Stuck> {
        let mut result = Err(format!("没能备齐动力站所需的 {item}"));
        for _ in 0..RETRIES {
            self.recover_station_stock(item, want);
            let deaths = self.diary.all.deaths;
            result = self.get(item, want);
            if self.have(item) >= want {
                return Ok(());
            }
            if self.diary.all.deaths == deaths || self.late() {
                break;
            }
        }
        result?;
        Err(format!("动力站缺少 {item}，需要 {want} 件"))
    }

    fn recover_station_stock(&mut self, item: &str, want: u32) {
        if self.have(item) < want && !self.graves.is_empty() {
            self.mind_night();
            self.fetch_grave();
        }
        self.fetch(item, want);
    }

    fn station_face(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let mut result = Err("动力站台位无法到达".into());
        for _ in 0..RETRIES {
            let deaths = self.diary.all.deaths;
            result = self.face(at);
            if result.is_ok() || self.diary.all.deaths == deaths || self.late() {
                break;
            }
        }
        result
    }
}
