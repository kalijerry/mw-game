//! 链路查询：哪些天线在哪、控制台够得到谁。

use super::{cell, AntennaState, Kind, RadioSite, Remote, Survey, ANTENNAS, NEIGHBOURS};
use mw_radio::{Antenna, Payload};
use mw_world::BlockPos;
use std::collections::BTreeMap;

impl RadioSite {
    pub(super) fn antennas(&self) -> Vec<(BlockPos, Antenna)> {
        self.pieces
            .iter()
            .filter_map(|(&p, id)| {
                let Some(&Kind::Antenna(n)) = self.kinds.get(id) else {
                    return None;
                };
                let (_, band, size) = ANTENNAS[usize::from(n)];
                let channel = self.channels.get(&p).copied().unwrap_or(0);
                let at = cell(p);
                Some((
                    p,
                    Antenna {
                        at,
                        band,
                        size,
                        channel,
                    },
                ))
            })
            .collect()
    }

    pub(super) fn is(&self, p: BlockPos, kind: Kind) -> bool {
        self.pieces.get(&p).and_then(|id| self.kinds.get(id)) == Some(&kind)
    }

    /// `pos` 是不是控制台。
    pub fn is_console(&self, pos: BlockPos) -> bool {
        self.is(pos, Kind::Console)
    }

    /// `pos` 是终端时给出它是否放开遥控。
    pub fn terminal(&self, pos: BlockPos) -> Option<bool> {
        self.is(pos, Kind::Terminal)
            .then(|| self.open.contains(&pos))
    }

    /// `pos` 是天线时给出它的状态。
    pub fn antenna(&self, pos: BlockPos) -> Option<AntennaState> {
        let all = self.antennas();
        let i = all.iter().position(|&(p, _)| p == pos)?;
        let list: Vec<Antenna> = all.iter().map(|&(_, a)| a).collect();
        let me = list[i];
        let unsurveyed = all
            .iter()
            .filter(|(_, other)| mw_radio::in_range(&me, other))
            .filter_map(|&(p, _)| self.survey(pos, p))
            .map(Survey::unsurveyed)
            .min();
        Some(AntennaState {
            band: me.band,
            size: me.size,
            channel: me.channel,
            jammed: mw_radio::jammed(&list).contains(&i),
            unsurveyed,
        })
    }

    fn survey(&self, a: BlockPos, b: BlockPos) -> Option<&Survey> {
        self.surveys.get(&(a.min(b), a.max(b)))
    }

    /// `console` 处控制台够得到的终端，按位置排序。
    pub fn remotes(&self, console: BlockPos) -> Vec<Remote> {
        if !self.is_console(console) {
            return Vec::new();
        }
        let all = self.antennas();
        let list: Vec<Antenna> = all.iter().map(|&(_, a)| a).collect();
        let beside = |a: BlockPos, b: BlockPos| NEIGHBOURS.iter().any(|&d| a.offset(d) == b);
        let sources: Vec<usize> = (0..all.len())
            .filter(|&i| beside(console, all[i].0))
            .collect();
        let reached = mw_radio::solve(&list, &sources, |i, j| {
            self.survey(all[i].0, all[j].0)?.blocked()
        });
        let mut found: BTreeMap<BlockPos, Payload> = BTreeMap::new();
        for (i, payload) in reached {
            for d in NEIGHBOURS {
                let at = all[i].0.offset(d);
                if self.is(at, Kind::Terminal) {
                    let best = found.entry(at).or_insert(payload);
                    *best = (*best).max(payload);
                }
            }
        }
        found
            .into_iter()
            .map(|(at, payload)| Remote {
                at,
                payload,
                open: self.open.contains(&at),
                stopped: self.stopped.contains(&at),
            })
            .collect()
    }
}
