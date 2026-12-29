//! 附着空间的读档与存档，与区块写在同一批次。
use super::{running, Decks, DECKS_DOMAIN};
use anyhow::{anyhow, Result};
use mw_forge_ring::decode_owner;
use mw_save::StateStore;
use mw_space_store::{SaveLedger, SpaceKey, Spaces};
use mw_space_walk::{
    decode_ring_state, legacy_ring_recovery_for, ring_shape_of, LegacyRecoveryReason,
    SavedRingPlayer, RING_VACUUM_TAG,
};
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::collections::{BTreeMap, BTreeSet};

/// 存档域：每座双塔天桥的建造原点，一行一个 `x y z`（与 `client/play/src/sky_towers.rs` 一致）。
const SKY_TOWERS_DOMAIN: &str = "sky_towers";

fn open_towers(store: &mut dyn StateStore) -> Result<Vec<BlockPos>> {
    let read = store.read_state(SKY_TOWERS_DOMAIN)?;
    let text = String::from_utf8(read.unwrap_or_default())
        .map_err(|e| anyhow!("{SKY_TOWERS_DOMAIN}: {e}"))?;
    let origin = |line: &str| {
        let n: Vec<Coord> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
        match n[..] {
            [x, y, z] => Ok(BlockPos::new(x, y, z)),
            _ => Err(anyhow!("存档里双塔天桥的位置读不出：{line}")),
        }
    };
    text.lines().map(origin).collect()
}

fn save_towers(towers: &[BlockPos], store: &mut dyn StateStore) -> Result<()> {
    if towers.is_empty() {
        return Ok(());
    }
    let text: String = towers
        .iter()
        .map(|p| format!("{} {} {}\n", p.x, p.y, p.z))
        .collect();
    store.write_state(SKY_TOWERS_DOMAIN, text.as_bytes())?;
    Ok(())
}

/// 从旧单机环记录迁移的玩家运动状态与脱困提示。
pub(in crate::authority) struct LegacyPlayer {
    pub(in crate::authority) player: SavedRingPlayer,
    pub(in crate::authority) notice: Option<String>,
}

fn legacy_notice(reason: LegacyRecoveryReason) -> String {
    match reason {
        LegacyRecoveryReason::OuterDeck => {
            "检测到旧存档位于外甲板，服务端暂未启用安全绳约束，请返回内甲板".into()
        }
        LegacyRecoveryReason::LowSpin => {
            "检测到旧存档大环转速过低（接近失重），服务端暂未启用安全绳约束".into()
        }
    }
}

/// 开服读档时从大环记录提取的旧玩家与提示。
#[derive(Default)]
pub(in crate::authority) struct Legacy {
    pub(in crate::authority) players: BTreeMap<SpaceKey, LegacyPlayer>,
    pub(in crate::authority) notices: Vec<String>,
}

#[cfg(test)]
impl Legacy {
    pub(in crate::authority) fn insert_for_test(
        &mut self,
        key: SpaceKey,
        player: SavedRingPlayer,
        notice: Option<String>,
    ) {
        if let Some(msg) = &notice {
            self.notices.push(msg.clone());
        }
        self.players.insert(key, LegacyPlayer { player, notice });
    }
}

impl Decks {
    /// 读主维度的附着空间，没存过就是空的；损坏或跨维度则拒绝开服。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn open(
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self> {
        Self::open_in(
            store,
            blocks,
            mw_worldgen::dimension::DimensionId::main().as_str(),
        )
    }

    /// 读指定维度的附着空间，校验记录版本、有限数与维度归属；忽略熔星炉环的真空标记。
    pub(in crate::authority) fn open_in(
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
        dim_id: &str,
    ) -> Result<Self> {
        let (spaces, ledger, missing) =
            Spaces::load(store, blocks).map_err(|e| anyhow!("attached spaces: {e}"))?;
        if !missing.is_empty() {
            eprintln!("mw-network: attached spaces skip unknown blocks {missing:?}");
        }
        let (mut rings, mut owners, mut vacuum) =
            (BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
        let mut legacy = Legacy::default();
        // 首尾相接的才是大环，其余是载具，第一次推进时由车队认领。
        for (key, space) in spaces.iter().filter(|(_, s)| s.wrap().is_some()) {
            let state = decode_ring_state(space.note())
                .map_err(|e| anyhow!("attached space {}: {e}", key.0))?;
            state
                .check_dim(dim_id)
                .map_err(|e| anyhow!("attached space {}: {e}", key.0))?;
            let owner = decode_owner(space.note());
            if owner.is_none() && state.extensions.iter().any(|l| l == RING_VACUUM_TAG) {
                vacuum.insert(key);
            }
            if let Some(player) = state.player {
                let align_ms = state.time_ms.unwrap_or(0);
                let notice = state
                    .migrated_from_legacy
                    .then(|| {
                        legacy_ring_recovery_for(
                            ring_shape_of(space),
                            &state.ring,
                            &player.carried,
                            align_ms,
                        )
                    })
                    .flatten()
                    .map(|rec| legacy_notice(rec.reason));
                if let Some(msg) = &notice {
                    legacy.notices.push(msg.clone());
                }
                legacy.players.insert(key, LegacyPlayer { player, notice });
            }
            rings.insert(key, state.ring);
            owners.extend(owner.map(|o| (key, o)));
        }
        let rev = match store.read_state(DECKS_DOMAIN)? {
            Some(bytes) => u64::from_le_bytes(
                bytes
                    .as_slice()
                    .try_into()
                    .map_err(|_| anyhow!("{DECKS_DOMAIN}: bad revision"))?,
            ),
            None => 0,
        };
        let saved_players = crate::authority::presence::load_saved(store)?;
        let fall = super::fall::DeckFall::open(store, blocks, &spaces)?;
        let enemies = super::enemy_ships::EnemyShips::open(store)?;
        let towers = open_towers(store)?;
        // 载具和环上的设备要重新报给工厂，内容在工厂自己的存档里停放着。
        let mut running = running::Running::default();
        spaces.iter().for_each(|(key, _)| running.touch(key));
        Ok(Self {
            running,
            spaces,
            logged: rings.keys().copied().collect(),
            rings,
            owners,
            vacuum,
            legacy,
            towers,
            ledger,
            rev,
            stamp: 1,
            saved_players,
            fall,
            enemies,
            ..Self::default()
        })
    }

    /// 写进与区块同一批次的存档。
    pub(in crate::authority) fn save(
        &mut self,
        store: &mut dyn StateStore,
        blocks: &dyn BlockRegistry,
    ) -> Result<()> {
        if let Some(yard) = &self.yard {
            yard.fleet.write_notes(&mut self.spaces);
        }
        self.spaces
            .save(store, &mut self.ledger, blocks)
            .map_err(|e| anyhow!("attached spaces: {e}"))?;
        if self.rev > 0 {
            store.write_state(DECKS_DOMAIN, &self.rev.to_le_bytes())?;
        }
        crate::authority::presence::save_saved(store, &self.saved_players)?;
        self.fall.save(store, blocks, &self.spaces)?;
        self.prune_enemies();
        self.enemies.sync_before_save(&self.guns);
        self.enemies.save(store)?;
        save_towers(&self.towers, store)?;
        Ok(())
    }

    /// 那一批没能提交：下次全部重写。
    pub(in crate::authority) fn save_failed(&mut self) {
        self.ledger = SaveLedger::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_towers_round_trip_and_deduplicate() {
        let blocks = crate::save_read::block_registry(["base:air"]).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut store = mw_save::DirStore::create(dir.path(), &blocks, Default::default()).unwrap();
        let mut decks = Decks::default();
        let origin = BlockPos::new(0, 64, 0);
        let far = BlockPos::new(10_000_000_000, 64, -10_000_000_000);
        decks.add_tower(origin);
        decks.add_tower(origin);
        decks.add_tower(far);
        assert_eq!(decks.towers(), &[origin, far]);
        decks.save(&mut store, &blocks).unwrap();

        let reopened = Decks::open(&mut store, &blocks).unwrap();
        assert_eq!(reopened.towers(), &[origin, far]);
    }
}
