//! 按合同页的收货数量备料、运箱和取货款。

use super::super::{decode_station_page, CRATE, CRATES, PLAN};
use crate::bot::{Bot, Stuck};
use mw_packs::{parse_draw, parse_put, parse_take, SitePage};
use mw_world::BlockPos;

impl Bot {
    pub(super) fn supply_station_phase(&mut self, desk: BlockPos) -> Result<(), Stuck> {
        loop {
            let page = self.read_station_page(desk)?;
            let sample = page
                .actions
                .iter()
                .find(|a| a.key.starts_with("contract_sample:"));
            if let Some(sample) = sample {
                self.station_button(desk, &sample.key)?;
                continue;
            }
            let Some((item, left)) = wants(&page) else {
                return Ok(());
            };
            // 进货格里等入账的货已经离开背包，也占这次交料的额度。
            let due = missing_from_pack(&page, item, left);
            if due > 0 {
                let batch = due.min(self.items.max_stack(self.id(item)?)).min(64);
                self.station_room(item, 2)?;
                self.station_get(item, batch)?;
                self.station_face(desk)?;
                self.try_station_insert(desk, item, batch);
            }
            self.wait_at_station();
        }
    }

    pub(super) fn haul_station_phase(
        &mut self,
        desk: BlockPos,
        site: BlockPos,
        (reward, reward_count): (&str, u32),
    ) -> Result<(), Stuck> {
        self.await_station_crates(desk, CRATES)?;
        let mut paid = false;
        loop {
            let page = self.read_station_page(site)?;
            let ready = count(&page, reward, parse_take);
            if ready > 0 {
                paid = true;
                self.station_room(reward, 2)?;
                self.station_face(site)?;
                self.take_named(site, reward, ready.min(reward_count));
            } else if paid {
                // 图纸可能刚取到就进了遗物箱，必须真拿在手里才能造绕缆机。
                if reward == PLAN {
                    self.recover_station_stock(PLAN, 1);
                    if self.have(PLAN) == 0 {
                        return Err("工地已结款，没能取回电气时代工艺图纸".into());
                    }
                }
                return Ok(());
            } else {
                let left = count(&page, CRATE, parse_put);
                let due = missing_from_pack(&page, CRATE, left);
                if due > 0 {
                    self.await_station_crates(desk, due)?;
                    self.station_face(site)?;
                    self.try_station_insert(site, CRATE, due);
                }
            }
            self.wait_at_station();
        }
    }

    fn await_station_crates(&mut self, desk: BlockPos, want: u32) -> Result<(), Stuck> {
        while self.have(CRATE) < want {
            self.recover_station_stock(CRATE, want);
            if self.have(CRATE) >= want {
                return Ok(());
            }
            let page = self.read_station_page(desk)?;
            let ready = count(&page, CRATE, parse_take);
            if ready > 0 {
                self.station_room(CRATE, want as usize)?;
                self.station_face(desk)?;
                let missing = want.saturating_sub(self.have(CRATE));
                if missing > 0 {
                    self.take_named(desk, CRATE, missing.min(ready));
                }
            }
            self.wait_at_station();
        }
        Ok(())
    }

    fn read_station_page(&mut self, at: BlockPos) -> Result<SitePage, Stuck> {
        loop {
            if self.late() {
                return Err(format!(
                    "动力站工程超过时限（台位 {},{},{}）",
                    at.x, at.y, at.z
                ));
            }
            self.station_face(at)?;
            let deaths = self.diary.all.deaths;
            let page = self
                .station_window(at)
                .as_deref()
                .and_then(decode_station_page);
            if let Some(page) = page {
                return Ok(page);
            }
            let name = crate::rigs::strip_ns(self.name(at));
            let is_station = matches!(name, "contract_desk" | "contract_site");
            if self.diary.all.deaths == deaths && !is_station {
                return Err(format!(
                    "动力站的台子不见了（{}, {}, {}）",
                    at.x, at.y, at.z
                ));
            }
            self.wait_at_station();
        }
    }

    fn try_station_insert(&mut self, at: BlockPos, item: &str, n: u32) {
        let n = n.min(self.have(item));
        if n > 0 {
            if let Err(e) = self.insert(at, item, n) {
                self.diary.note(format!("动力站放入 {item} 未确认：{e}"));
            }
        }
    }

    fn station_room(&mut self, item: &str, slots: usize) -> Result<(), Stuck> {
        if self.room() < slots {
            let held = self.have(item);
            self.keep(item, held);
            let stored = self.stow();
            self.release(item, held);
            stored?;
        }
        Ok(())
    }

    fn wait_at_station(&mut self) {
        self.mind_night();
        self.wait(20.0);
    }
}

fn wants(page: &SitePage) -> Option<(&str, u32)> {
    page.actions.iter().find_map(|a| parse_put(&a.key))
}

fn missing_from_pack(page: &SitePage, item: &str, wanted: u32) -> u32 {
    wanted.saturating_sub(count(page, item, parse_draw))
}

fn count(page: &SitePage, item: &str, decode: fn(&str) -> Option<(&str, u32)>) -> u32 {
    page.actions
        .iter()
        .filter_map(|a| decode(&a.key))
        .find_map(|(key, n)| (key == item).then_some(n))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_packs::SiteAction;

    #[test]
    fn only_matching_pending_input_offsets_the_contract_need() {
        let actions = [
            "put:firebrick:12",
            "draw:tube_steel:10",
            "draw:firebrick:5",
            "take:firebrick:3",
        ];
        let page = SitePage {
            kind: "contract".into(),
            rows: Vec::new(),
            actions: actions
                .into_iter()
                .map(|key| SiteAction {
                    key: key.into(),
                    target: "".into(),
                    op: "".into(),
                    args: "".into(),
                })
                .collect(),
        };
        let (item, wanted) = wants(&page).unwrap();
        assert_eq!(item, "firebrick");
        assert_eq!(missing_from_pack(&page, item, wanted), 7);
        assert_eq!(missing_from_pack(&page, item, 4), 0);
        assert_eq!(count(&page, item, parse_take), 3);
        assert_eq!(count(&page, CRATE, parse_take), 0);
    }
}
