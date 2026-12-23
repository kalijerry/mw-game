//! 附着空间的读档与存档，与区块写在同一批次。
use super::{running, Decks, DECKS_DOMAIN};
use anyhow::{anyhow, Result};
use mw_forge_ring::decode_owner;
use mw_save::StateStore;
use mw_space_store::{SaveLedger, SpaceKey, Spaces};
use mw_space_walk::{
    decode_ring_state, legacy_ring_recovery_for, ring_shape_of, LegacyRecovery, SavedRingPlayer,
    RING_VACUUM_TAG,
};
use mw_world::BlockRegistry;
use std::collections::{BTreeMap, BTreeSet};

/// 从旧单机环记录迁移的玩家运动状态与脱困保护。
pub(in crate::authority) struct LegacyPlayer {
    pub(in crate::authority) player: SavedRingPlayer,
    pub(in crate::authority) recovery: Option<LegacyRecovery>,
}

/// 开服读档时从大环记录提取的旧玩家与提示。
#[derive(Default)]
pub(in crate::authority) struct Legacy {
    pub(in crate::authority) players: BTreeMap<SpaceKey, LegacyPlayer>,
    pub(in crate::authority) notices: Vec<String>,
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
                let recovery = state.migrated_from_legacy.then(|| {
                    legacy_ring_recovery_for(
                        ring_shape_of(space),
                        &state.ring,
                        &player.carried,
                        align_ms,
                    )
                });
                let recovery = recovery.flatten();
                if let Some(rec) = &recovery {
                    legacy.notices.push(rec.warning.clone());
                }
                legacy
                    .players
                    .insert(key, LegacyPlayer { player, recovery });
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
            ledger,
            rev,
            stamp: 1,
            saved_players,
            fall,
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
        Ok(())
    }

    /// 那一批没能提交：下次全部重写。
    pub(in crate::authority) fn save_failed(&mut self) {
        self.ledger = SaveLedger::default();
    }
}
