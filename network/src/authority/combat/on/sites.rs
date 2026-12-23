//! 服务端的地面设施接线：按区块修订扫描设施方块，整秒结算的结果落到生物台账与地形。
//! 规则全在 `mw_mod_combat::host`（与单机同一份）；这里只读地形快照、写生物与方块。

use super::CombatServer;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_combat::host::{site_of, SiteKind};
use mw_session::PlayerId;
use mw_world::{coord, delta, BlockId, BlockPos, ChunkPos, Coord, LocalPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 设施扫描的状态：每个区块上次扫描时的修订，以及等着落地的路障损毁。
pub(super) struct SiteScan {
    names: Vec<String>,
    terrain_cursor: Option<u64>,
    seen: BTreeMap<ChunkPos, u64>,
    broken: Vec<[Coord; 3]>,
    /// 已经告诉过警报器宿主的通断。
    powered: BTreeMap<[Coord; 3], bool>,
    /// 每名玩家上次听到警报的时刻。
    rang: BTreeMap<PlayerId, u64>,
}

impl SiteScan {
    pub(super) fn new(names: &[String]) -> Self {
        Self {
            names: names.to_vec(),
            terrain_cursor: None,
            seen: BTreeMap::new(),
            broken: Vec::new(),
            powered: BTreeMap::new(),
            rang: BTreeMap::new(),
        }
    }

    pub(super) fn note_broken(&mut self, broken: &[[Coord; 3]]) {
        self.broken.extend_from_slice(broken);
    }

    /// 取走待落地的损毁，换成空气的方块编辑。
    pub(super) fn take_broken(&mut self) -> Vec<(BlockPos, BlockId)> {
        self.broken
            .drain(..)
            .map(|[x, y, z]| (BlockPos::new(x, y, z), BlockId(0)))
            .collect()
    }

    fn name(&self, id: BlockId) -> &str {
        self.names.get(id.0 as usize).map_or("", String::as_str)
    }
}

/// 警报一直响着时，隔这么久（游戏毫秒）再提醒一次。
const REMIND_MS: u64 = 10_000;

impl CombatServer {
    /// 把电路给警报器的通断告诉战斗宿主，只发变了的。
    fn power_sirens(&mut self, signal: &dyn Fn([Coord; 3]) -> bool, now: u64) {
        let sirens: BTreeMap<_, _> = self
            .host
            .sites()
            .into_iter()
            .filter(|(_, kind)| *kind == SiteKind::Siren)
            .map(|(at, _)| (at, signal(at)))
            .collect();
        for (&at, &on) in &sirens {
            if self.sites.powered.get(&at) != Some(&on) {
                self.host.siren_power(now, at, on);
            }
        }
        self.sites.powered = sirens;
    }

    /// 扫描修订变了的区块，让设施登记与方块一致，再把结算推进到 `now`。
    /// 返回被陷阱击倒的敌怪编号，调用方移除生物。
    pub(super) fn sync_and_settle(
        &mut self,
        terrain: &TerrainSnapshot,
        revs: &BTreeMap<[Coord; 3], u64>,
        players: &[(PlayerId, [f64; 3])],
        signal: &dyn Fn([Coord; 3]) -> bool,
        now: u64,
    ) -> Vec<u64> {
        for (cp, chunk, rev) in
            terrain.stale_chunks(&mut self.sites.terrain_cursor, &self.sites.seen, revs)
        {
            self.sites.seen.insert(cp, rev);
            let origin = [cp.x, cp.y, cp.z].map(|v| v * coord(CHUNK_SIZE));
            // 登记在册却不在本区块方块里的设施先撤销，再登记新出现的。
            for (bp, _) in self.host.sites() {
                let local = [0, 1, 2].map(|k| delta(bp[k], origin[k]));
                if local.iter().any(|v| !(0..CHUNK_SIZE).contains(v)) {
                    continue;
                }
                let id = chunk.get(LocalPos::new(
                    local[0] as u8,
                    local[1] as u8,
                    local[2] as u8,
                ));
                self.host.sync_block(now, bp, self.sites.name(id));
            }
            let ours = |id| site_of(self.sites.name(id)).is_some();
            if !chunk.present().any(ours) {
                continue;
            }
            for x in 0..CHUNK_SIZE as u8 {
                for y in 0..CHUNK_SIZE as u8 {
                    for z in 0..CHUNK_SIZE as u8 {
                        let id = chunk.get(LocalPos::new(x, y, z));
                        let name = self.sites.name(id);
                        if site_of(name).is_some() {
                            let at = [
                                origin[0] + Coord::from(x),
                                origin[1] + Coord::from(y),
                                origin[2] + Coord::from(z),
                            ];
                            self.host.sync_block(now, at, name);
                        }
                    }
                }
            }
        }
        let cells: Vec<(u64, [Coord; 3])> = players
            .iter()
            .map(|&(id, f)| (id.0, f.map(|v| v.floor() as Coord)))
            .collect();
        self.power_sirens(signal, now);
        let out = self.host.settle(now, &cells);
        for player in out.alerted.iter().flat_map(|(_, ids)| ids) {
            let player = PlayerId(*player);
            let last = self.sites.rang.get(&player);
            if last.is_none_or(|&at| now.saturating_sub(at) >= REMIND_MS) {
                self.sites.rang.insert(player, now);
                self.told.push((player, "警报器响了".into()));
            }
        }
        out.killed.into_iter().map(|(id, _)| id).collect()
    }
}
