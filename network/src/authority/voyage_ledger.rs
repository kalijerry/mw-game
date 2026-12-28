//! 联机远行站点的账：每个维度一处站点和货运时钟，整份存在主维度的 `authority-voyage` 域，
//! 改动整份写进交接日志。规则在 `mw_voyage::station` 与 `freight`。

use super::handoff_hook::Part;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Result};
use mw_coord::Coord;
use mw_save::StateStore;
use mw_voyage::freight::PERIOD_MS;
use mw_voyage::outpost::{Interior, Outpost};
use mw_voyage::station::Station;
use std::collections::BTreeMap;

/// 日志域名，也是存档域名。
pub(super) const DOMAIN: &str = "authority-voyage";
pub(super) type Stations = BTreeMap<String, Station>;
/// 一座前哨：维度名和控制台位置。
pub(super) type SiteKey = (String, [Coord; 3]);

/// 全部维度的远行站点和货运时钟。
#[derive(Default)]
pub(super) struct VoyageHost {
    pub(super) rev: u64,
    pub(super) stations: Stations,
    /// 本次开服之前已经走过的货运时间；世界时钟每次开服从零起。
    base_ms: u64,
    /// 主维度世界时钟，每次推进时记下：换进外域处理命令时读不到主维度。
    pub(super) world_ms: u64,
    pub(super) last_step: u64,
    /// 外域里各玩家的防护额度。只在内存里：重开服务器按满额算。
    pub(super) gauges: BTreeMap<u64, mw_voyage::protect::Gauge>,
    /// 取过电的能量簇。同样只在内存里：重开服务器按满储能算。
    pub(super) clusters: BTreeMap<[Coord; 3], mw_voyage::reef::Charge>,
    /// 各前哨的生保账，随账存盘。
    pub(super) outposts: BTreeMap<SiteKey, Outpost>,
    /// 上一秒查到的气密舱室，只在内存里；还能庇护人的才留着。
    pub(super) rooms: BTreeMap<SiteKey, Interior>,
}

impl VoyageHost {
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut host = Self::default();
        if let Some(bytes) = store.read_state(DOMAIN)? {
            host.load(&bytes)?;
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没用过远行的服务器不多写一个域。
        if self.rev > 0 {
            let bytes = encode(self.rev, self.clock(), &self.stations, &self.outposts)?;
            store.write_state(DOMAIN, &bytes)?;
        }
        Ok(())
    }

    pub(super) fn clock(&self) -> u64 {
        self.base_ms + self.world_ms
    }

    fn load(&mut self, bytes: &[u8]) -> Result<()> {
        let mut rest = bytes;
        let mut take = |n: usize| -> Result<&[u8]> {
            ensure!(rest.len() >= n, "{DOMAIN} 记录截断了");
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let rev = u64::from_le_bytes(take(8)?.try_into()?);
        let clock = u64::from_le_bytes(take(8)?.try_into()?);
        let mut stations = Stations::new();
        for _ in 0..take(1)?[0] {
            let len = usize::from(take(1)?[0]);
            let dim = String::from_utf8(take(len)?.to_vec())?;
            let len = u32::from_le_bytes(take(4)?.try_into()?) as usize;
            let station = Station::decode(take(len)?).map_err(|e| anyhow!(e))?;
            stations.insert(dim, station);
        }
        let len = u32::from_le_bytes(take(4)?.try_into()?) as usize;
        let outposts: Vec<(SiteKey, Outpost)> = serde_json::from_slice(take(len)?)?;
        ensure!(rest.is_empty(), "{DOMAIN} 记录长度不对");
        // 存档点之后靠日志找回的账可能比存下的时钟新：时钟不能落在账的后面。
        let booked = stations.values().map(|s| s.freight.next_ms);
        let booked = booked.map(|t| t.saturating_sub(PERIOD_MS)).max();
        self.base_ms = self.base_ms.max(clock).max(booked.unwrap_or(0));
        (self.rev, self.stations) = (rev, stations);
        self.outposts = outposts.into_iter().collect();
        Ok(())
    }

    /// 换成 `next` 的日志部分。写进日志之后调 [`Self::apply`]。
    pub(super) fn part(&self, next: &Stations) -> Result<Part> {
        Ok(Part {
            name: DOMAIN.to_owned(),
            pre: self.rev,
            post: self.rev + 1,
            stage: encode(self.rev + 1, self.clock(), next, &self.outposts)?,
        })
    }

    pub(super) fn apply(&mut self, next: Stations) {
        self.rev += 1;
        self.stations = next;
    }
}

fn encode(
    rev: u64,
    clock: u64,
    stations: &Stations,
    outposts: &BTreeMap<SiteKey, Outpost>,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    out.extend(rev.to_le_bytes());
    out.extend(clock.to_le_bytes());
    out.push(stations.len() as u8);
    for (dim, station) in stations {
        out.push(dim.len() as u8);
        out.extend(dim.as_bytes());
        let bytes = station.encode();
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    let sites = serde_json::to_vec(&outposts.iter().collect::<Vec<_>>())?;
    out.extend((sites.len() as u32).to_le_bytes());
    out.extend(sites);
    Ok(out)
}

/// 重放日志里的整份账。
pub(super) fn redo(st: &mut AuthorityState, stage: &[u8], post_rev: u64) -> Result<()> {
    st.story.voyage.load(stage)?;
    if st.story.voyage.rev != post_rev {
        bail!("domain {DOMAIN} redone to revision {}", st.story.voyage.rev);
    }
    Ok(())
}
