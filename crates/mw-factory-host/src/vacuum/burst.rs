//! 一次性吸取：玩家动作（搬运棒头）指定一只箱子、范围和放行名单，下一步推进时吸一次。
//! 不落存档；箱子可以是任何普通容器，归属与守恒仍由吸取动作核对。

use super::{Cell, VacuumCandidate, VacuumSite};
use std::sync::Arc;

/// 排着队的一次吸取。
pub(super) struct Burst {
    chest: Cell,
    range: i32,
    allow: Arc<[String]>,
}

impl VacuumSite {
    /// 排一次吸取。名单为空什么也不吸，直接不排。
    pub fn burst(&mut self, chest: Cell, range: i32, mut names: Vec<String>) {
        names.sort_unstable();
        names.dedup();
        if !names.is_empty() {
            self.bursts.push(Burst {
                chest,
                range,
                allow: names.into(),
            });
        }
    }

    /// 有没有排着的一次性吸取。
    pub fn has_burst(&self) -> bool {
        !self.bursts.is_empty()
    }

    /// 取出排着的一次性吸取，对范围内的掉落给出请求；同一箱子的请求相邻。
    pub fn take_bursts(
        &mut self,
        now_ms: u64,
        drops: impl IntoIterator<Item = (u64, [f64; 3])>,
    ) -> Vec<VacuumCandidate> {
        let bursts = std::mem::take(&mut self.bursts);
        let drops: Vec<_> = drops.into_iter().collect();
        let mut out = Vec::new();
        for b in bursts {
            for &(id, point) in &drops {
                let near = (0..3).all(|a| {
                    point[a].is_finite()
                        && (point[a].floor() as i64).abs_diff(b.chest[a] as i64) <= b.range as u64
                });
                if near {
                    out.push(VacuumCandidate {
                        chest: b.chest,
                        drop_id: id,
                        pulse: now_ms,
                        now_ms,
                        range: b.range,
                        allow: Some(b.allow.clone()),
                        any_chest: true,
                    });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::VacuumSite;

    #[test]
    fn a_burst_asks_once_for_drops_in_range_and_names_the_kinds() {
        let mut site = VacuumSite::default();
        site.burst([0, 0, 0], 4, vec![]);
        assert!(!site.has_burst());
        site.burst([0, 0, 0], 4, vec!["stone".into(), "stone".into()]);
        let drops = [(1, [4.5, 0., 0.]), (2, [5.5, 0., 0.])];
        let got = site.take_bursts(10, drops);
        assert_eq!(got.len(), 1);
        assert_eq!((got[0].drop_id, got[0].any_chest), (1, true));
        assert_eq!(got[0].allow.as_deref().unwrap().len(), 1);
        assert!(site.take_bursts(11, drops).is_empty());
    }
}
