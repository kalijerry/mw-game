//! 工地台：收成套箱，收齐一期就把实物排进待建清单。

use crate::board::{add, Pos, Stage};
use crate::{Board, Book, Depot, SiteRule};

fn gap_sq(a: Pos, b: Pos) -> u128 {
    let d = |i: usize| u128::from(a[i].abs_diff(b[i]));
    d(0).saturating_mul(d(0))
        .saturating_add(d(2).saturating_mul(d(2)))
}

/// 这个位置够不够格当 `rule` 的工地。
pub(crate) fn fits(rule: &SiteRule, office: Pos, at: Pos, water: bool) -> bool {
    let need = u128::from(rule.distance);
    gap_sq(office, at) >= need * need
        && (water || !rule.water)
        && rule.altitude.is_none_or(|y| at[1] >= y)
}

/// 朝向 `turn`（0 北、1 东、2 南、3 西）下，台子右、背方向的偏移换成世界偏移。
fn turned([x, y, z]: [i32; 3], turn: u8) -> [i64; 3] {
    let (x, y, z) = (i64::from(x), i64::from(y), i64::from(z));
    match turn % 4 {
        0 => [x, y, z],
        1 => [-z, y, x],
        2 => [-x, y, -z],
        _ => [z, y, -x],
    }
}

impl Board {
    /// 各工地收货；收齐一期的排建造、结款、进下一期。
    pub(crate) fn ship(&mut self, book: &Book, depot: &mut dyn Depot) {
        let sites: Vec<Pos> = self
            .sites
            .iter()
            .filter(|s| s.1.powered)
            .map(|s| s.0)
            .collect();
        for at in sites {
            let ids: Vec<String> = self.active.keys().cloned().collect();
            for id in ids {
                let Some(c) = book.get(&id) else { continue };
                let Some(rule) = &c.site else { continue };
                let Some((_, desk)) = self.sites.iter().find(|s| s.0 == at) else {
                    continue;
                };
                let (turn, water) = (desk.turn, desk.water);
                let Some(p) = self.active.get_mut(&id) else {
                    continue;
                };
                let here = match p.site {
                    Some((locked, _)) => locked == at,
                    None => fits(rule, p.packed_at, at, water),
                };
                if p.stage != Stage::Shipping || !here {
                    continue;
                }
                let Some(phase) = c.phases.get(p.phase) else {
                    continue;
                };
                let room = phase.crates.saturating_sub(p.received);
                let got = depot.take(at, &rule.crate_item, room);
                if got == 0 {
                    continue;
                }
                p.received += got;
                let (_, turn) = *p.site.get_or_insert((at, turn));
                if p.received < phase.crates {
                    continue;
                }
                for brick in &phase.build {
                    let span =
                        |i: usize| brick.from[i].min(brick.to[i])..=brick.from[i].max(brick.to[i]);
                    for x in span(0) {
                        for y in span(1) {
                            for z in span(2) {
                                let d = turned([x, y, z], turn);
                                let cell = [0, 1, 2].map(|i| at[i].saturating_add(d[i]));
                                self.builds.push((cell, brick.block.clone()));
                            }
                        }
                    }
                }
                let reward = phase.reward.clone();
                self.advance_phase(c, &id);
                if let Some(desk) = self.site_mut(at) {
                    for (item, n) in reward {
                        add(&mut desk.owed, &item, n);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_highland_site_refuses_low_ground_however_far() {
        let rule = SiteRule {
            distance: 16,
            water: false,
            altitude: Some(90),
            oversize: false,
            crate_item: "crate".to_owned(),
        };
        assert!(!fits(&rule, [0, 64, 0], [500, 89, 0], false));
        assert!(fits(&rule, [0, 64, 0], [500, 90, 0], false));
        assert!(!fits(&rule, [0, 64, 0], [15, 200, 0], false));
    }
}
